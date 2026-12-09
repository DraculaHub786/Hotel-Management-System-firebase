"""Regression tests: demo accounts and the in-memory database must never coexist with real Firebase data,
startup must seed once, and the Firestore rules must stay server-only."""
import os, subprocess, sys, pathlib
import pytest
from app import demo_mode as dm
import app.firebase_db as fdb

ROOT = pathlib.Path(__file__).resolve().parent
ENV_KEYS = ('DEMO_MODE', 'ALLOW_DEMO_IN_PROD', 'DEMO_PASSWORD', 'FIREBASE_CREDENTIALS_JSON', 'FIREBASE_CREDENTIALS_BASE64',
            'BOOTSTRAP_ADMIN_EMAIL', 'BOOTSTRAP_ADMIN_PASSWORD', 'WEB_CONCURRENCY')


@pytest.fixture(autouse=True)
def clean_env(monkeypatch):
    for k in ENV_KEYS:
        monkeypatch.delenv(k, raising=False)
    monkeypatch.setenv('FLASK_ENV', 'development')
    monkeypatch.setenv('FIREBASE_CREDENTIALS_PATH', '/nonexistent/firebase-credentials.json')
    saved = fdb._db
    yield
    fdb._db = saved


# ---- when demo mode is allowed ----
def test_demo_on_by_default_in_dev_without_credentials():
    assert dm.demo_mode() is True

def test_demo_off_by_default_in_production(monkeypatch):
    monkeypatch.setenv('FLASK_ENV', 'production')
    assert dm.demo_mode() is False

def test_explicit_false_wins(monkeypatch):
    monkeypatch.setenv('DEMO_MODE', 'false')
    assert dm.demo_mode() is False

def test_demo_and_firebase_credentials_cannot_coexist(monkeypatch):
    monkeypatch.setenv('DEMO_MODE', 'true'); monkeypatch.setenv('FIREBASE_CREDENTIALS_JSON', '{}')
    with pytest.raises(dm.DemoModeError):
        dm.validate()

def test_demo_in_production_needs_explicit_flag(monkeypatch):
    monkeypatch.setenv('FLASK_ENV', 'production'); monkeypatch.setenv('DEMO_MODE', 'true')
    with pytest.raises(dm.DemoModeError):
        dm.validate()
    monkeypatch.setenv('ALLOW_DEMO_IN_PROD', 'true')
    dm.validate()


# ---- the database is never silently swapped for the demo one ----
def test_broken_firebase_credentials_never_fall_back_to_demo_db(monkeypatch):
    monkeypatch.setenv('FIREBASE_CREDENTIALS_JSON', 'this is not json')
    fdb._db = None
    with pytest.raises(RuntimeError):
        fdb.get_db()
    assert fdb._db is None

def test_no_credentials_and_demo_off_refuses_to_start(monkeypatch):
    monkeypatch.setenv('DEMO_MODE', 'false')
    fdb._db = None
    with pytest.raises(RuntimeError):
        fdb.get_db()
    assert fdb._db is None


# ---- seeding ----
def test_demo_database_is_created_and_seeded_exactly_once(monkeypatch):
    created = []
    orig = fdb.InMemoryFirestore.__init__
    monkeypatch.setattr(fdb.InMemoryFirestore, '__init__', lambda self, *a, **k: (created.append(1), orig(self, *a, **k))[1])
    fdb._db = None
    db = fdb.get_db()
    assert len(created) == 1, 'seeding must not build further databases (old bug: hundreds)'
    assert fdb.get_db() is db
    emails = {(d.to_dict() or {}).get('email') for d in db.collection('users').stream()}
    assert {'admin@nur-e-haya.com', 'user@nur-e-haya.com', 'chef@nur-e-haya.com'} <= emails
    assert len(emails) == 21

def test_demo_password_is_configurable(monkeypatch):
    from app.auth.routes import verify_password
    monkeypatch.setenv('DEMO_PASSWORD', 'Another#Demo9')
    fdb._db = None
    db = fdb.get_db()
    admin = next(d.to_dict() for d in db.collection('users').stream() if d.to_dict().get('email') == 'admin@nur-e-haya.com')
    assert verify_password('Another#Demo9', admin['password']) and not verify_password('Hotel@123', admin['password'])

def test_seeding_never_touches_a_real_client(monkeypatch):
    from app.auth import routes
    class RealLooking:                       # anything that is not the in-memory demo database
        def collection(self, name): raise AssertionError('demo seeding touched a non-demo database')
    monkeypatch.setenv('DEMO_MODE', 'true')
    monkeypatch.setattr(fdb, '_db', RealLooking())
    routes.init_seed_users()                 # must return without touching it

def test_demo_mock_settings_hold_no_payment_secrets():
    fdb._db = None
    s = fdb.get_db().collection('settings').document('general').get().to_dict()
    assert s is not None
    assert not any('secret' in k.lower() for k in s)


# ---- bootstrap admin for real deployments ----
def test_bootstrap_admin_requires_strong_password_and_is_idempotent(monkeypatch):
    from app.auth import routes
    fdb._db = None; fdb.get_db()
    monkeypatch.setenv('BOOTSTRAP_ADMIN_EMAIL', 'owner@example.com')
    monkeypatch.setenv('BOOTSTRAP_ADMIN_PASSWORD', 'weak')
    assert routes.bootstrap_admin() is False
    monkeypatch.setenv('BOOTSTRAP_ADMIN_PASSWORD', 'Str0ng!Passw0rd')
    assert routes.bootstrap_admin() is True
    assert routes.bootstrap_admin() is False
    u = [d.to_dict() for d in fdb.users_col().where('email', '==', 'owner@example.com').stream()]
    assert len(u) == 1 and u[0]['role'] == 'super_admin' and routes.verify_password('Str0ng!Passw0rd', u[0]['password'])
    assert 'Str0ng!Passw0rd' not in str(u[0])


# ---- login page ----
def test_login_page_hides_demo_logins_unless_demo_mode(monkeypatch):
    from app import app
    c = app.test_client()
    monkeypatch.setenv('DEMO_MODE', 'false')
    html = c.get('/login').get_data(as_text=True)
    assert 'Hotel@123' not in html and 'demo-chip' not in html and 'Quick Demo Logins' not in html
    monkeypatch.setenv('DEMO_MODE', 'true'); monkeypatch.setenv('DEMO_PASSWORD', 'Showcase#7')
    html = c.get('/login').get_data(as_text=True)
    assert 'demo-chip' in html and 'Showcase#7' in html and 'Hotel@123' not in html and 'Demo mode' in html


# ---- config + rules ----
def _run_config(env, tmp_path):
    e = {k: v for k, v in os.environ.items() if k not in ('SECRET_KEY', 'FLASK_ENV')}
    e.update(env)
    e['PYTHONPATH'] = str(ROOT) + (os.pathsep + e['PYTHONPATH'] if e.get('PYTHONPATH') else '')
    return subprocess.run([sys.executable, '-c', 'import config'], cwd=tmp_path, env=e, capture_output=True, text=True)

def test_secret_key_is_mandatory_outside_dev_and_test(tmp_path):
    r = _run_config({'FLASK_ENV': 'production'}, tmp_path)
    assert r.returncode != 0 and 'SECRET_KEY' in r.stderr
    assert _run_config({'FLASK_ENV': 'staging'}, tmp_path).returncode != 0
    assert _run_config({'FLASK_ENV': 'development'}, tmp_path).returncode == 0

def test_firestore_rules_are_server_only():
    rules = (ROOT / 'firestore.rules').read_text()
    for private in ('/users/', '/settings/', '/bookings/', '/orders/', '/transactions/', '/audit_logs/'):
        assert f'match {private}' not in rules, f'{private} must not have client rules'
    assert 'isAuthenticated' not in rules
    assert 'match /{document=**}' in rules and 'allow read, write: if false' in rules
    assert rules.count('allow write: if false') >= 3 and 'allow write: if true' not in rules

def test_procfile_defaults_to_production():
    assert 'FLASK_ENV=${FLASK_ENV:-production}' in (ROOT / 'Procfile').read_text()


def test_demo_db_ids_never_collide_when_records_are_added_in_a_burst():
    """Regression: ids were doc_<ms>_<random 100-999>; same-millisecond adds overwrote each other (lost records)."""
    fdb._db = None
    col = fdb.get_db().collection('collision_probe')
    for i in range(3000):
        col.add({'n': i})
    assert len(list(col.stream())) == 3000
