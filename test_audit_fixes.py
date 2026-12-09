"""Regression tests for the full-app audit: payment hardening (real mode), newsletter, fake reviews."""
import pytest
from app import app
import app.firebase_db as fdb

@pytest.fixture(autouse=True)
def _testing_mode(monkeypatch):
    monkeypatch.setitem(app.config, 'TESTING', True)      # same as the rest of the suite (CSRF has its own tests below)


GUEST_A = ('user@nur-e-haya.com', 'guest', None)
GUEST_B = ('member@nur-e-haya.com', 'guest', None)
FRONT = ('frontdesk@nur-e-haya.com', 'front_desk', 'front_desk')
ADMIN = ('admin@nur-e-haya.com', 'admin', None)


def client_as(who):
    c = app.test_client()
    if who:
        with c.session_transaction() as s:
            s['user_email'], s['user_role'], s['staff_role'], s['user_name'], s['property_id'] = who[0], who[1], who[2], who[0].split('@')[0], 'prop_1'
    return c


@pytest.fixture
def real_mode(monkeypatch):
    """Strict (non-demo) behaviour on the in-memory database."""
    fdb.get_db()
    monkeypatch.setenv('DEMO_MODE', 'false')
    yield


@pytest.fixture
def txn():
    fdb.get_db()
    fdb.transactions_col().document('T_A').set({'transaction_id': 'T_A', 'user_email': GUEST_A[0], 'amount': 1000.0, 'phone': '9990001111',
                                                'status': 'pending', 'payment_status': 'pending', 'category': 'room'})
    yield 'T_A'
    fdb.transactions_col().document('T_A').delete()


# ---------------- payments, real mode ----------------
def test_unknown_transaction_is_404_and_nothing_is_created(real_mode):
    c = client_as(GUEST_A)
    assert c.get('/pay/NOPE').status_code == 404
    assert c.get('/pay/NOPE/otp').status_code == 404
    assert c.get('/api/transactions/NOPE/status').status_code == 404
    assert client_as(ADMIN).post('/api/transactions/NOPE/simulate-pay').status_code == 404
    assert not fdb.transactions_col().document('NOPE').get().exists, 'a GET must not create transaction records'

def test_other_guests_cannot_see_or_touch_my_transaction(real_mode, txn):
    b = client_as(GUEST_B)
    assert b.get('/pay/T_A').status_code == 403
    assert b.get('/pay/T_A/otp').status_code == 403
    assert b.get('/api/transactions/T_A/status').status_code == 403
    assert b.post('/api/transactions/T_A/simulate-pay').status_code == 403

def test_guest_cannot_mark_their_own_bill_paid(real_mode, txn):
    r = client_as(GUEST_A).post('/api/transactions/T_A/simulate-pay')
    assert r.status_code == 403
    assert fdb.transactions_col().document('T_A').get().to_dict()['status'] == 'pending'

def test_staff_can_confirm_payment(real_mode, txn):
    assert client_as(FRONT).post('/api/transactions/T_A/simulate-pay').status_code == 200
    assert fdb.transactions_col().document('T_A').get().to_dict()['status'] == 'paid'

def test_no_otp_is_generated_shown_or_logged_outside_demo(real_mode, txn, capsys):
    r = client_as(GUEST_A).get('/pay/T_A/otp')
    assert r.status_code == 302 and r.headers['Location'].endswith('/pay/T_A/qr')
    assert 'otp' not in (fdb.transactions_col().document('T_A').get().to_dict())
    assert 'OTP' not in capsys.readouterr().out

def test_status_requires_login(real_mode, txn):
    assert client_as(None).get('/api/transactions/T_A/status').status_code in (401, 302)

def test_qr_needs_configured_payee_and_valid_amount(real_mode, txn, monkeypatch):
    c = client_as(GUEST_A)
    monkeypatch.delenv('UPI_PAYEE_VPA', raising=False)
    assert c.post('/api/payment/create-qr', json={'txn_id': 'T_A'}).status_code == 503
    monkeypatch.setenv('UPI_PAYEE_VPA', 'myhotel@okbank')
    r = c.post('/api/payment/create-qr', json={'txn_id': 'T_A'})
    assert r.status_code == 200 and 'pa=myhotel%40okbank' in r.get_json()['data']['qr_payload'] and 'hotel@icici' not in r.get_data(as_text=True)
    assert c.post('/api/payment/create-qr', json={'amount': 0}).status_code == 400

def test_other_guest_cannot_create_qr_for_my_transaction(real_mode, txn, monkeypatch):
    monkeypatch.setenv('UPI_PAYEE_VPA', 'myhotel@okbank')
    assert client_as(GUEST_B).post('/api/payment/create-qr', json={'txn_id': 'T_A'}).status_code == 403


# ---------------- payments, demo mode keeps working ----------------
def test_demo_mode_payment_flow_is_unchanged(txn):
    c = client_as(GUEST_A)
    assert c.get('/pay/T_A/otp').status_code == 200                      # simulated OTP page
    assert c.get('/pay/SOME_NEW_ID').status_code == 200                  # demo fabricates a sample bill
    assert c.post('/api/transactions/T_A/simulate-pay').status_code == 200


# ---------------- newsletter ----------------
def _clean_newsletter():
    for d in list(fdb.newsletter_col().stream()):
        d.reference.delete()

def test_newsletter_subscribe_is_stored_idempotent_and_validated():
    fdb.get_db(); _clean_newsletter()
    c = client_as(None)
    assert c.post('/api/newsletter/subscribe', json={'email': 'not-an-email'}).status_code == 400
    assert c.post('/api/newsletter/subscribe', json={}).status_code == 400
    for _ in range(2):
        assert c.post('/api/newsletter/subscribe', json={'email': ' Fan@Example.com '}).status_code == 200
    docs = [d.to_dict() for d in fdb.newsletter_col().stream()]
    assert len(docs) == 1 and docs[0]['email'] == 'fan@example.com' and docs[0]['status'] == 'active'

def test_check_subscription_only_answers_for_the_signed_in_user():
    fdb.get_db(); _clean_newsletter()
    client_as(None).post('/api/newsletter/subscribe', json={'email': GUEST_A[0]})
    assert client_as(None).get(f'/api/newsletter/check-subscription?email={GUEST_A[0]}').get_json()['data']['subscribed'] is False
    assert client_as(GUEST_A).get('/api/newsletter/check-subscription').get_json()['data']['subscribed'] is True
    # B asking about A's address learns nothing: the query parameter is ignored
    assert client_as(GUEST_B).get(f'/api/newsletter/check-subscription?email={GUEST_A[0]}').get_json()['data']['subscribed'] is False

def test_unsubscribe_updates_status_and_export_is_real_and_safe():
    fdb.get_db(); _clean_newsletter()
    c = client_as(None)
    c.post('/api/newsletter/subscribe', json={'email': 'a@example.com'}); c.post('/api/newsletter/subscribe', json={'email': '=1+1@evil.com'})
    c.post('/api/newsletter/unsubscribe', json={'email': 'a@example.com'})
    csv_text = client_as(ADMIN).get('/api/newsletter/export').get_data(as_text=True)
    assert 'a@example.com,unsubscribed' in csv_text and 'guest@example.com' not in csv_text
    assert "'=1+1@evil.com" in csv_text and ',=1+1@evil.com' not in csv_text and not any(l.startswith('=') for l in csv_text.splitlines())
    assert client_as(GUEST_A).get('/api/newsletter/export').status_code in (401, 403, 302)
    html = client_as(ADMIN).get('/admin/newsletter').get_data(as_text=True)
    assert 'vip.guest@gmail.com' not in html and 'tcs.com' not in html


# ---------------- fake reviews ----------------
def test_invented_reviews_only_in_demo_mode(monkeypatch):
    fdb.get_db()
    for d in list(fdb.reviews_col().stream()): d.reference.delete()
    c = client_as(None)
    assert 'Claire Dupont' in c.get('/crm/reviews').get_data(as_text=True)          # demo
    monkeypatch.setenv('DEMO_MODE', 'false')
    assert 'Claire Dupont' not in c.get('/crm/reviews').get_data(as_text=True)      # real site


# ---------------- CSRF ----------------
def _csrf_client(who):
    c = client_as(who)
    return c

def test_csrf_is_enforced_even_for_sessions_that_never_received_a_token(monkeypatch):
    monkeypatch.setitem(app.config, 'TESTING', False); monkeypatch.setitem(app.config, 'CSRF_TEST_BYPASS', False)
    c = client_as(GUEST_B)                                   # logged in, no _csrf_token yet (old code skipped the check here)
    r = c.post('/api/newsletter/subscribe', json={'email': 'x@example.com'})
    assert r.status_code == 403 and 'CSRF' in r.get_data(as_text=True)

def test_csrf_accepts_the_right_token_and_rejects_wrong_ones(monkeypatch):
    monkeypatch.setitem(app.config, 'TESTING', False); monkeypatch.setitem(app.config, 'CSRF_TEST_BYPASS', False)
    c = client_as(GUEST_B)
    html = c.get('/dashboard').get_data(as_text=True)         # rendering a page creates the session token
    import re
    token = re.search(r'name="csrf-token" content="([^"]+)"', html).group(1)
    ok = c.post('/api/newsletter/subscribe', json={'email': 'tok@example.com'}, headers={'X-CSRF-Token': token})
    assert ok.status_code == 200
    assert c.post('/api/newsletter/subscribe', json={'email': 'tok2@example.com'}, headers={'X-CSRF-Token': token + 'x'}).status_code == 403
    assert c.post('/api/newsletter/subscribe', json={'email': 'tok3@example.com'}).status_code == 403


# ---------------- access control: no unauthenticated writes, no anonymous staff data ----------------
STAFF_LISTS = ['/api/housekeeping/tasks', '/api/laundry/tasks', '/api/maintenance/tickets', '/api/security/incidents', '/api/concierge/requests']

def test_no_unauthenticated_write_routes_remain():
    import tools.audit_app as audit
    leaks = audit.anon_writes()
    assert leaks == [], f'unauthenticated write routes: {leaks}'

@pytest.mark.parametrize('url', STAFF_LISTS)
def test_staff_lists_are_not_public_or_guest_visible(url):
    assert client_as(None).get(url).status_code in (401, 302)
    assert client_as(GUEST_A).get(url).status_code == 403
    assert client_as(ADMIN).get(url).status_code == 200

def test_guest_cannot_create_staff_records_but_can_make_a_request():
    g = client_as(GUEST_A)
    assert g.post('/api/housekeeping/tasks', json={'room': '101'}).status_code == 403
    assert g.post('/api/security/incidents', json={'type': 'x'}).status_code == 403
    assert g.post('/api/laundry/tasks', json={'items': []}).status_code == 403
    assert g.patch('/api/maintenance/tickets/abc', json={'status': 'resolved'}).status_code == 403
    r = g.post('/api/service-requests', json={'description': 'towels', 'user_email': 'victim@example.com', 'status': 'completed'})
    assert r.status_code == 200
    saved = fdb.service_requests_col().document(r.get_json()['data']['id']).get().to_dict()
    assert saved['user_email'] == GUEST_A[0] and saved['status'] == 'pending'        # owner/status cannot be spoofed

def test_concierge_post_stores_only_whitelisted_fields():
    r = client_as(GUEST_A).post('/api/concierge/requests', json={'type': 'taxi', 'details': 'airport', 'status': 'completed', 'is_admin': True, 'user_email': 'x@y.z'})
    assert r.status_code == 200
    saved = fdb.concierge_requests_col().document(r.get_json()['data']['id']).get().to_dict()
    assert saved['status'] == 'pending' and saved['user_email'] == GUEST_A[0] and 'is_admin' not in saved and saved['type'] == 'taxi'


# ---------------- dining order status ----------------
def _order(oid='ord_t1', status='pending', owner=GUEST_A[0], **extra):
    fdb.get_db()
    fdb.orders_col().document(oid).set({'order_no': 'ORD-' + oid, 'user_email': owner, 'status': status, 'total': 500.0, **extra})
    return oid

KITCHEN = ('kitchen@nur-e-haya.com', 'kitchen', 'kitchen')

def test_guest_may_only_cancel_their_own_unstarted_order():
    oid = _order()
    g = client_as(GUEST_A)
    assert g.patch(f'/api/orders/{oid}/status', json={'status': 'served'}).status_code == 403
    assert g.patch(f'/api/orders/{oid}/status', json={'status': 'paid'}).status_code == 403
    assert client_as(GUEST_B).patch(f'/api/orders/{oid}/status', json={'status': 'cancelled'}).status_code == 403
    assert g.patch(f'/api/orders/{oid}/status', json={'status': 'cancelled'}).status_code == 200
    oid2 = _order('ord_t2', status='preparing')
    assert g.patch(f'/api/orders/{oid2}/status', json={'status': 'cancelled'}).status_code == 403   # too late: kitchen started

def test_anonymous_cannot_change_order_status():
    assert client_as(None).patch('/api/orders/ord_t1/status', json={'status': 'served'}).status_code in (401, 302)

def test_order_status_is_validated():
    oid = _order('ord_t3'); k = client_as(KITCHEN)
    for bad in (None, '', 'DROP TABLE', 'a' * 50, 123, 'x'):
        assert k.patch(f'/api/orders/{oid}/status', json={'status': bad}).status_code == 400
    assert k.patch(f'/api/orders/{oid}/status', json={'status': 'preparing'}).status_code == 200

def test_room_charge_is_posted_once_even_if_delivered_is_sent_twice():
    oid = _order('ord_t4', status='delivering', payment_method='room_charge', room_number='101')
    k = client_as(KITCHEN)
    for _ in range(3):
        assert k.patch(f'/api/orders/{oid}/status', json={'status': 'delivered'}).status_code == 200
    charges = [d for d in fdb.transactions_col().where('reference_no', '==', 'ORD-ord_t4').stream()]
    assert len(charges) == 1, 'repeating "delivered" must not bill the room again'

def test_real_mode_unknown_order_is_404(real_mode):
    assert client_as(KITCHEN).patch('/api/orders/ghost/status', json={'status': 'preparing'}).status_code == 404

def test_delivery_otp_is_really_checked_in_real_mode(real_mode):
    oid = _order('ord_t5', status='delivering', total=3000.0, otp='482913')
    k = client_as(KITCHEN)
    for bad in ('', '1234', '119284', 'wrong_otp', '000000'):
        assert k.patch(f'/api/orders/{oid}/status', json={'status': 'delivered', 'otp': bad}).status_code == 400, bad
    assert k.patch(f'/api/orders/{oid}/status', json={'status': 'delivered', 'otp': '482913'}).status_code == 200

def test_order_without_issued_code_needs_manager_override(real_mode):
    oid = _order('ord_t6', status='delivering', total=3000.0)
    assert client_as(KITCHEN).patch(f'/api/orders/{oid}/status', json={'status': 'delivered', 'otp': 'anything'}).status_code == 400
    assert client_as(ADMIN).patch(f'/api/orders/{oid}/status', json={'status': 'delivered', 'otp': 'x'}).status_code == 200


# ---------------- order pricing is decided by the server ----------------
def _menu_item(available=True):
    fdb.get_db()
    docs = [d for d in fdb.menu_col().stream() if (d.to_dict() or {}).get('price')]
    d = docs[0]; d.reference.update({'available': available, 'is_available': available})
    return d.id, d.to_dict()

def test_client_supplied_price_is_ignored():
    iid, md = _menu_item()
    r = client_as(GUEST_A).post('/api/orders', json={'items': [{'id': iid, 'name': md['name'], 'price': 1, 'qty': 2}], 'payment_method': 'room_charge', 'room_number': '101'})
    assert r.status_code == 200
    order = fdb.orders_col().document(r.get_json()['data']['order_id']).get().to_dict()
    assert order['items'][0]['price'] == float(md['price']) and order['subtotal'] == round(float(md['price']) * 2, 2)

@pytest.mark.parametrize('qty', [0, -3, 'abc', 1000, None, 2.5e9])
def test_bad_quantities_are_rejected_not_500(qty):
    iid, md = _menu_item()
    r = client_as(GUEST_A).post('/api/orders', json={'items': [{'id': iid, 'name': md['name'], 'qty': qty}]})
    assert r.status_code == 400

def test_unavailable_items_cannot_be_ordered():
    iid, md = _menu_item(available=False)
    try:
        r = client_as(GUEST_A).post('/api/orders', json={'items': [{'id': iid, 'name': md['name'], 'qty': 1}]})
        assert r.status_code == 400 and 'unavailable' in r.get_data(as_text=True)
    finally:
        _menu_item(available=True)

def test_free_text_items_only_in_demo_and_never_with_negative_price(monkeypatch):
    c = client_as(GUEST_A)
    assert c.post('/api/orders', json={'items': [{'name': 'Imaginary dish', 'price': 10, 'qty': 1}]}).status_code == 200      # demo fixture style
    assert c.post('/api/orders', json={'items': [{'name': 'Imaginary dish', 'price': -500, 'qty': 1}]}).status_code == 400
    monkeypatch.setenv('DEMO_MODE', 'false')
    assert c.post('/api/orders', json={'items': [{'name': 'Imaginary dish', 'price': 10, 'qty': 1}]}).status_code == 400

def test_seeded_demo_orders_use_qty_so_kitchen_screens_show_a_number():
    fdb.get_db()
    for d in fdb.orders_col().stream():
        for it in (d.to_dict() or {}).get('items', []):
            assert 'qty' in it, f'order {d.id} item {it} has no qty (kitchen screen showed "undefined")'


# ---------------- concierge board, currency, wording, contacts ----------------
CONCIERGE = ('concierge@nur-e-haya.com', 'concierge', 'concierge')

def test_concierge_board_shows_concierge_requests_not_the_housekeeping_board():
    fdb.get_db()
    rid = client_as(GUEST_A).post('/api/concierge/requests', json={'type': 'taxi', 'details': 'Airport at 6am', 'room_number': '202'}).get_json()['data']['id']
    html = client_as(CONCIERGE).get('/staff/concierge').get_data(as_text=True)
    assert 'Airport at 6am' in html and 'Room 202' in html and 'Housekeeping: Task Board' not in html
    assert client_as(CONCIERGE).patch(f'/api/concierge/{rid}/status', json={'status': 'in_progress'}).status_code == 200
    assert client_as(CONCIERGE).patch(f'/api/concierge/{rid}/status', json={'status': 'hacked'}).status_code == 400
    assert client_as(GUEST_A).patch(f'/api/concierge/{rid}/status', json={'status': 'completed'}).status_code == 403

def test_inr_filter_uses_indian_grouping_and_drops_trailing_zero():
    from app import format_inr
    assert [format_inr(x) for x in (25392.0, 812400, 1234567.5, 999, 0, -1500.25, 100000)] == ['25,392', '8,12,400', '12,34,567.50', '999', '0', '-1,500.25', '1,00,000']
    assert format_inr('n/a') == 'n/a' and format_inr(None) is None

def test_manager_dashboard_has_no_float_noise_and_correct_plural():
    html = client_as(('manager@nur-e-haya.com', 'manager', None)).get('/manager').get_data(as_text=True)
    assert '.0<' not in html.split('Today')[1][:400] if 'Today' in html else True
    assert '1 rooms' not in html

def test_support_contacts_are_configurable_and_not_a_personal_address(monkeypatch):
    html = client_as(GUEST_A).get('/dashboard').get_data(as_text=True)
    assert 'afjalansari29162' not in html and 'mailto:support@nur-e-haya.com' in html
    monkeypatch.setenv('SUPPORT_EMAIL', 'help@myhotel.com')
    assert 'mailto:help@myhotel.com' in client_as(GUEST_A).get('/dashboard').get_data(as_text=True)

def test_inr_filter_never_turns_a_missing_field_into_a_500():
    from jinja2 import Environment
    from app import format_inr
    env = Environment(); env.filters['inr'] = format_inr
    assert env.from_string('₹{{ r.price|inr }}').render(r={}) == '₹'
    assert env.from_string('₹{{ (r.a * r.b)|inr }}').render(r={'a': 3, 'b': 1500}) == '₹4,500'
    assert env.from_string('₹{{ (r.x or 0)|inr }}').render(r={}) == '₹0'
