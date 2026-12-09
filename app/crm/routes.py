import hashlib
import re
import io
import csv
import logging
from datetime import datetime
from flask import Blueprint, render_template, request, jsonify, session, redirect, url_for, Response
from app.firebase_db import (
    newsletter_col,
    reviews_col, loyalty_points_log_col, users_col, settings_col
)
from app import demo_mode as _dm
from app.auth.decorators import login_required, role_required, access
from api_utils import api_success, api_error, permission_denied

logger = logging.getLogger(__name__)

crm_bp = Blueprint('crm', __name__)

# SCR-87: Loyalty Points & Rewards
@crm_bp.route('/crm/loyalty', methods=['GET'])
@login_required
def loyalty_points():
    email = session.get('user_email')
    col = users_col()
    docs = list(col.where('email', '==', email).limit(1).get())
    user_data = docs[0].to_dict() if docs else {}
    points = user_data.get('loyalty_points', 150 if user_data.get('role') == 'member' else 25)
    tier = user_data.get('membership_tier') or ("VIP Platinum" if points > 500 else ("Gold Member" if points > 100 else "Silver Traveler"))
    discount = user_data.get('discount_pct', 15 if "Platinum" in tier else (10 if "Gold" in tier else 5))
    
    return render_template('crm/loyalty.html', points=points, tier=tier, discount=discount)

@crm_bp.route('/api/crm/loyalty/redeem', methods=['POST'])
@login_required
def api_redeem_points():
    data = request.get_json() or {}
    perk_name = data.get('perk_name', 'Complimentary Voucher')
    points_cost = int(data.get('points_cost', 0))
    email = session.get('user_email')

    if not email:
        return api_error("User not logged in", 401)
    if points_cost <= 0:
        return api_error("Invalid points cost", 400)

    docs = list(users_col().where('email', '==', email).limit(1).get())
    if not docs:
        return api_error("User record not found", 404)

    user_doc = docs[0]
    user_data = user_doc.to_dict()
    current_points = int(user_data.get('loyalty_points', 0))

    if current_points < points_cost:
        return api_error(f"Insufficient loyalty points. Balance: {current_points}, Required: {points_cost}", 400)

    new_points = current_points - points_cost
    user_doc.reference.update({"loyalty_points": new_points})

    now_iso = datetime.utcnow().isoformat() + "Z"
    loyalty_points_log_col().add({
        "user_email": email,
        "points_delta": -points_cost,
        "balance_after": new_points,
        "description": f"Redeemed perk: {perk_name}",
        "created_at": now_iso
    })

    return api_success({
        "message": f"Successfully redeemed '{perk_name}'!",
        "remaining_points": new_points
    })

@crm_bp.route('/api/crm/loyalty/adjust', methods=['POST'])
@role_required('admin', 'manager')
def api_adjust_points():
    data = request.get_json() or {}
    email = data.get('user_email')
    points_delta = int(data.get('points_delta', 0))
    reason = data.get('reason', 'Administrative adjustment')

    if not email:
        return api_error("User email is required", 400)

    docs = list(users_col().where('email', '==', email).limit(1).get())
    if not docs:
        return api_error("User not found", 404)

    user_doc = docs[0]
    curr = int(user_doc.to_dict().get('loyalty_points', 0))
    new_points = max(0, curr + points_delta)
    user_doc.reference.update({"loyalty_points": new_points})

    loyalty_points_log_col().add({
        "user_email": email,
        "points_delta": points_delta,
        "balance_after": new_points,
        "description": reason,
        "created_at": datetime.utcnow().isoformat() + "Z"
    })

    return api_success({"message": f"Updated loyalty points for {email} to {new_points}", "new_points": new_points})

# SCR-88: Membership Management
@crm_bp.route('/crm/memberships', methods=['GET'])
@role_required('admin', 'manager')
def memberships_manage():
    members = [d.to_dict() for d in users_col().where('role', '==', 'member').stream()]
    return render_template('crm/memberships.html', members=members)

@crm_bp.route('/api/crm/memberships/tier', methods=['POST'])
@role_required('admin', 'manager')
def api_upgrade_tier():
    data = request.get_json() or {}
    email = data.get('user_email')
    tier = data.get('tier', 'VIP Gold Club')
    discount_pct = int(data.get('discount_pct', 10))

    if not email:
        return api_error("User email is required", 400)

    docs = list(users_col().where('email', '==', email).limit(1).get())
    if not docs:
        return api_error("User not found", 404)

    user_doc = docs[0]
    user_doc.reference.update({
        "membership_tier": tier,
        "discount_pct": discount_pct
    })

    return api_success({"message": f"Successfully updated {email} to {tier} ({discount_pct}% off)."})


# SCR-89: Reviews & Feedback (with moderation)
@crm_bp.route('/crm/reviews', methods=['GET', 'POST'])
@access(read='public', write=None)
def reviews_view():
    if request.method == 'GET':
        revs = [d.to_dict() for d in reviews_col().where('status', '==', 'approved').stream()]
        if not revs and _dm.demo_mode():     # invented sample reviews are for the demo only, never on a real site
            revs = [
                {"guest_name": "Aarav Mehta", "rating": 5, "comment": "Unmatched hospitality, stunning sea views, and world-class dining!", "date": "2026-09-10"},
                {"guest_name": "Claire Dupont", "rating": 5, "comment": "The Ayur Spa and personalized concierge made our anniversary truly unforgettable.", "date": "2026-09-08"}
            ]
        return render_template('crm/reviews.html', reviews=revs)

    # Post review
    data = request.get_json() or {}
    reviews_col().add({
        "guest_name": session.get('user_name', 'Guest'),
        "user_email": session.get('user_email', 'guest@nur-e-haya.com'),
        "rating": int(data.get('rating', 5)),
        "comment": data.get('comment', ''),
        "status": "pending", # moderated
        "created_at": datetime.utcnow().isoformat() + "Z"
    })
    return api_success({"message": "Thank you for your feedback! Review submitted for moderation."})

@crm_bp.route('/api/reviews/<id>/moderate', methods=['POST'])
@role_required('admin', 'manager')
def moderate_review(id):
    data = request.get_json() or {}
    new_status = data.get('status', 'approved') # approved / hidden
    doc = reviews_col().document(str(id)).get()
    if doc.exists:
        doc.reference.update({"status": new_status})
        return api_success({"message": f"Review marked {new_status}"})
    return api_error(message="Review not found", status=404)

# SCR-90: Newsletter & Campaigns
def _subscriber_id(email: str) -> str:
    return hashlib.sha256(email.strip().lower().encode()).hexdigest()[:24]


_EMAIL_RE = re.compile(r'^[^@\s]+@[^@\s]+\.[^@\s]{2,}$')


def _csv_safe(v):
    """Neutralise spreadsheet formula injection (cells starting with = + - @ are executed by Excel/Sheets)."""
    v = '' if v is None else str(v)
    return "'" + v if v[:1] in ('=', '+', '-', '@', '\t', '\r') else v


@crm_bp.route('/admin/newsletter', methods=['GET'])
@role_required('admin', 'super_admin')
def admin_newsletter():
    subs = []
    for d in newsletter_col().stream():
        x = d.to_dict() or {}
        subs.append({"email": x.get('email', ''), "subscribed_at": (x.get('subscribed_at') or '')[:16].replace('T', ' '),
                     "status": x.get('status', 'active'), "source": x.get('source', '')})
    subs.sort(key=lambda r: r['subscribed_at'], reverse=True)
    active = sum(1 for r in subs if r['status'] == 'active')
    stats = {"total": len(subs), "active": active, "unsubscribed": len(subs) - active}
    return render_template('admin_newsletter.html', stats=stats, subscribers=subs)

@crm_bp.route('/api/newsletter/subscribe', methods=['POST'])
def api_newsletter_subscribe():
    data = request.get_json(silent=True) or {}
    email = str(data.get('email', '')).strip().lower()
    if not email or len(email) > 254 or not _EMAIL_RE.match(email):
        return api_error(message="A valid email is required", status=400)
    now = datetime.utcnow().isoformat() + "Z"
    ref = newsletter_col().document(_subscriber_id(email))
    existing = ref.get()
    first = (existing.to_dict() or {}).get('subscribed_at') if existing.exists else None
    ref.set({"email": email, "status": "active", "subscribed_at": first or now, "updated_at": now,
             "source": str(data.get('source', 'website'))[:60]}, merge=True)
    return api_success({"message": "Successfully subscribed to our newsletter!"})

@crm_bp.route('/api/newsletter/unsubscribe', methods=['POST'])
def api_newsletter_unsubscribe():
    data = request.get_json(silent=True) or {}
    email = str(data.get('email') or session.get('user_email') or '').strip().lower()
    if email:
        ref = newsletter_col().document(_subscriber_id(email))
        if ref.get().exists:
            ref.set({"status": "unsubscribed", "updated_at": datetime.utcnow().isoformat() + "Z"}, merge=True)
    return api_success({"message": "Successfully unsubscribed."})   # same answer either way: no account enumeration

@crm_bp.route('/api/newsletter/check-subscription', methods=['GET'])
def api_check_subscription():
    """Only reports the SIGNED-IN user's own subscription. Never answers for an arbitrary email (that allowed
    enumeration of guest/staff addresses); the old version also returned subscribed=true for everyone."""
    email = (session.get('user_email') or '').strip().lower()
    if not email:
        return api_success({"subscribed": False})
    doc = newsletter_col().document(_subscriber_id(email)).get()
    return api_success({"subscribed": bool(doc.exists and (doc.to_dict() or {}).get('status') == 'active')})

@crm_bp.route('/api/newsletter/export', methods=['GET'])
@role_required('admin', 'super_admin')
def export_newsletter():
    output = io.StringIO()
    writer = csv.writer(output)
    writer.writerow(['Email', 'Status', 'Subscribed At', 'Source'])
    for d in newsletter_col().stream():
        x = d.to_dict() or {}
        writer.writerow([_csv_safe(x.get('email')), _csv_safe(x.get('status', 'active')), _csv_safe(x.get('subscribed_at')), _csv_safe(x.get('source'))])
    output.seek(0)
    return Response(output.getvalue(), mimetype="text/csv", headers={"Content-Disposition": "attachment;filename=subscribers.csv"})
