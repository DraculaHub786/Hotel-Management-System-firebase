import hmac
import os
import sys
import logging
from flask import Flask, render_template, request, jsonify, session, redirect, url_for
from flask_cors import CORS
from config import Config, DevelopmentConfig, ProductionConfig, TestingConfig
from app.firebase_db import get_db

# CRITICAL protobuf setting
os.environ['PROTOCOL_BUFFERS_PYTHON_IMPLEMENTATION'] = 'python'

logging.basicConfig(level=logging.INFO)
logger = logging.getLogger(__name__)


def format_inr(value, decimals=None):
    """Indian digit grouping (12,34,567.50). Non-numbers are returned unchanged. Whole amounts drop the '.0'."""
    from jinja2 import Undefined
    if isinstance(value, Undefined):
        return ''                     # a missing field prints nothing, exactly as before the filter existed
    try:
        n = float(value)
    except (TypeError, ValueError):
        return value
    neg, n = n < 0, abs(n)
    if decimals is None:
        decimals = 0 if abs(n - round(n)) < 0.005 else 2
    whole, _, frac = f"{n:.{decimals}f}".partition('.')
    if len(whole) > 3:
        head, tail, groups = whole[:-3], whole[-3:], []
        while len(head) > 2:
            groups.insert(0, head[-2:]); head = head[:-2]
        if head:
            groups.insert(0, head)
        whole = ','.join(groups + [tail])
    return ('-' if neg else '') + whole + ('.' + frac if frac else '')

def create_app(config_class=None):
    if config_class is None:
        env = os.getenv('FLASK_ENV', 'development')
        if env == 'production':
            config_class = ProductionConfig
        elif env == 'testing':
            config_class = TestingConfig
        else:
            config_class = DevelopmentConfig
    elif isinstance(config_class, str):
        config_map = {
            'production': ProductionConfig,
            'testing': TestingConfig,
            'development': DevelopmentConfig
        }
        config_class = config_map.get(config_class.lower(), DevelopmentConfig)

    app = Flask(__name__, template_folder='../templates', static_folder='../static')
    app.config.from_object(config_class)
    app.config['SEND_FILE_MAX_AGE_DEFAULT'] = 3600

    # Cache-bust static URLs by mtime so browser caches static assets at 0ms while edits take effect immediately
    @app.url_defaults
    def _static_cache_buster(endpoint, values):
        if endpoint == 'static' and 'filename' in values and 'v' not in values:
            filepath = os.path.join(app.static_folder, values['filename'])
            try:
                values['v'] = int(os.stat(filepath).st_mtime)
            except OSError:
                pass

    import gzip
    @app.after_request
    def _compress_response(response):
        if (
            response.direct_passthrough
            or response.status_code < 200
            or response.status_code >= 300
            or 'Content-Encoding' in response.headers
            or response.mimetype == 'text/event-stream'
            or 'gzip' not in request.headers.get('Accept-Encoding', '').lower()
        ):
            return response
        data = response.get_data()
        if len(data) < 1024:
            return response
        ct = (response.content_type or '').lower()
        if not any(t in ct for t in ('text/', 'application/json', 'application/javascript', 'image/svg+xml')):
            return response
        compressed = gzip.compress(data, compresslevel=5)
        if len(compressed) < len(data):
            response.set_data(compressed)
            response.headers['Content-Encoding'] = 'gzip'
            response.headers['Content-Length'] = len(compressed)
            vary = response.headers.get('Vary')
            if not vary:
                response.headers['Vary'] = 'Accept-Encoding'
            elif 'accept-encoding' not in vary.lower():
                response.headers['Vary'] = f"{vary}, Accept-Encoding"
        return response

    # Configure restricted CORS per Security Fix 5
    raw_origins = os.getenv('ALLOWED_ORIGINS', '')
    allowed_origins = [o.strip() for o in raw_origins.split(',') if o.strip()]
    if not allowed_origins:
        allowed_origins = ['http://localhost:5000', 'http://127.0.0.1:5000', 'https://nur-e-haya.onrender.com']
    CORS(app, origins=allowed_origins if os.getenv('FLASK_ENV') == 'production' else '*', supports_credentials=True)

    # CSRF Protection per Security Fix 4
    import secrets
    def get_or_create_csrf_token():
        if '_csrf_token' not in session:
            session['_csrf_token'] = secrets.token_hex(24)
        return session['_csrf_token']

    app.jinja_env.globals['csrf_token'] = get_or_create_csrf_token

    @app.before_request
    def validate_csrf():
        if request.method in ('GET', 'HEAD', 'OPTIONS', 'TRACE'):
            return
        if app.config.get('TESTING') or app.config.get('CSRF_TEST_BYPASS'):
            return
        if request.path.startswith(('/api/auth/invite/accept', '/api/invite/', '/api/login', '/api/register', '/api/google-auth', '/api/auth/google')):
            return
        # Every logged-in state-changing request needs the token. Previously the check was skipped when the session
        # had not yet been given a token (`'_csrf_token' in session`), which left a gap for token-less sessions.
        if session.get('user_email'):
            token = request.headers.get('X-CSRF-Token')
            if not token and request.form:
                token = request.form.get('csrf_token')
            if not token and request.is_json:
                data = request.get_json(silent=True) or {}
                token = data.get('csrf_token')
            expected = session.get('_csrf_token')
            if not token or not expected or not hmac.compare_digest(str(token), str(expected)):
                if request.path.startswith('/api/'):
                    return jsonify({"ok": False, "message": "Invalid or missing CSRF token."}), 403
                return render_template('permission_denied.html', message="Invalid or missing CSRF token.", user_role=session.get('user_role', 'guest')), 403

    # Initialize Firestore
    db = get_db()

    # Register Blueprints
    from app.auth.routes import auth_bp, init_seed_users, bootstrap_admin
    from app.core.routes import core_bp
    from app.frontdesk.routes import frontdesk_bp
    from app.dining.routes import dining_bp
    from app.services.routes import services_bp
    from app.maintenance.routes import maintenance_bp
    from app.concierge.routes import concierge_bp
    from app.payments.routes import payments_bp
    from app.events.routes import events_bp
    from app.security.routes import security_bp
    from app.manager.routes import manager_bp
    from app.admin.routes import admin_bp
    from app.crm.routes import crm_bp

    app.register_blueprint(auth_bp)
    app.register_blueprint(core_bp)
    app.register_blueprint(frontdesk_bp)
    app.register_blueprint(dining_bp)
    app.register_blueprint(services_bp)
    app.register_blueprint(maintenance_bp)
    app.register_blueprint(concierge_bp)
    app.register_blueprint(payments_bp)
    app.register_blueprint(events_bp)
    app.register_blueprint(security_bp)
    app.register_blueprint(manager_bp)
    app.register_blueprint(admin_bp)
    app.register_blueprint(crm_bp)

    # Demo accounts exist only in demo mode (in-memory DB); real deployments get an optional env-based first admin.
    from app import demo_mode as _dm
    _dm.validate()
    try:
        init_seed_users()      # no-op unless demo mode + in-memory DB
        bootstrap_admin()      # no-op unless BOOTSTRAP_ADMIN_* are set
    except Exception as e:
        logger.warning(f"Initial seed execution deferred: {e}")

    app.jinja_env.filters['inr'] = format_inr

    @app.context_processor
    def _inject_demo_mode():
        return {'demo_mode': _dm.demo_mode(), 'demo_password': _dm.demo_password(),
                'support_email': os.getenv('SUPPORT_EMAIL', 'support@nur-e-haya.com'),
                'support_phone': os.getenv('SUPPORT_PHONE', '+91 80105 72845')}

    # Root route
    @app.route('/')
    def index():
        if 'user_email' in session:
            from app.auth.routes import get_role_redirect
            return redirect(get_role_redirect(session.get('user_role', 'guest')))
        return render_template('landing.html')

    @app.route('/landing')
    def landing():
        return render_template('landing.html')

    @app.route('/api/health', methods=['GET'])
    def health():
        return jsonify({"ok": True, "status": "healthy", "service": "nur-e-haya-os"})

    # Error handlers
    @app.errorhandler(403)
    def forbidden(e):
        if request.path.startswith('/api/'):
            return jsonify({"ok": False, "message": "You do not have permission to perform this action."}), 403
        return render_template('permission_denied.html', message="Forbidden: Access Denied", user_role=session.get('user_role', 'guest')), 403

    @app.errorhandler(404)
    def not_found(e):
        if request.path.startswith('/api/'):
            return jsonify({"ok": False, "message": "Resource not found."}), 404
        return render_template('permission_denied.html', message="Page Not Found", user_role=session.get('user_role', 'guest')), 404

    @app.errorhandler(500)
    def server_error(e):
        logger.error(f"Internal server error: {e}")
        if request.path.startswith('/api/'):
            return jsonify({"ok": False, "message": "Internal server error occurred."}), 500
        return render_template('permission_denied.html', message="Internal Server Error", user_role=session.get('user_role', 'guest')), 500

    return app

# Instantiate top-level application instance for `from app import app`
app = create_app()

# Re-export legacy symbols needed by unit tests
from app.auth.routes import (
    is_valid_password,
    is_valid_staff_password,
    check_login_rate_limit,
    record_failed_login,
    clear_failed_login,
    get_role_redirect,
    hash_password,
    verify_password
)
