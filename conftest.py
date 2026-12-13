"""pytest configuration.

CSRF is enforced for every logged-in state-changing request. The functional test-suite drives the API directly from
sessions that never rendered a page (so they hold no token); it opts out through CSRF_TEST_BYPASS. The tests that
verify CSRF itself (test_audit_fixes.py: "CSRF" section) switch the bypass off again.
"""
import os
import pytest

# The scripts in tools/ are standalone programs (python tools/xxx.py) that happen to end in _test.py. They start servers and
# browsers and exit the process, so pytest must never import them.
collect_ignore_glob = ['tools/*']

# Isolate pytest from local firebase-credentials.json so tests run against the seeded in-memory demo database
# instead of mutating a real Firebase project or disabling demo-mode test fixtures.
if not os.getenv('PYTEST_USE_REAL_FIREBASE'):
    os.environ['FIREBASE_CREDENTIALS_PATH'] = os.path.join(os.path.dirname(__file__), '__nonexistent_pytest_creds__.json')
    os.environ.pop('FIREBASE_CREDENTIALS_JSON', None)
    os.environ.pop('FIREBASE_CREDENTIALS_BASE64', None)


@pytest.fixture(autouse=True)
def _csrf_test_bypass():
    from app import app
    previous = app.config.get('CSRF_TEST_BYPASS')
    app.config['CSRF_TEST_BYPASS'] = True
    yield
    app.config['CSRF_TEST_BYPASS'] = previous
