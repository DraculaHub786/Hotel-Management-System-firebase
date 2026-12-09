"""Demo mode: the ONE place that decides whether demo accounts and the in-memory demo database may exist.

Rules (enforced by validate(), which runs before any database is chosen):
  * Demo accounts and demo data live only in the in-memory demo database. They are never written to Firebase.
  * Demo mode and Firebase credentials can never be active together.
  * Demo mode is ON when DEMO_MODE=true, or when DEMO_MODE is unset, FLASK_ENV is development/testing and no
    Firebase credentials are configured (so local development and CI keep working with zero setup).
  * In production, demo mode additionally needs ALLOW_DEMO_IN_PROD=true (for a public showcase with no real data).
  * DEMO_MODE=false turns it off explicitly.
Environment: DEMO_MODE, ALLOW_DEMO_IN_PROD, DEMO_PASSWORD (default Hotel@123, shown on the login page in demo mode only).
"""
import os

_TRUE = {'1', 'true', 'yes', 'on'}
DEFAULT_DEMO_PASSWORD = 'Hotel@123'


class DemoModeError(RuntimeError):
    pass


def flask_env() -> str:
    return os.getenv('FLASK_ENV', 'development').strip().lower()


def firebase_configured() -> bool:
    """True when any Firebase credential source is present (the real database must be used)."""
    return bool(os.getenv('FIREBASE_CREDENTIALS_JSON') or os.getenv('FIREBASE_CREDENTIALS_BASE64')
                or os.path.exists(os.getenv('FIREBASE_CREDENTIALS_PATH', 'firebase-credentials.json')))


def _requested():
    v = os.getenv('DEMO_MODE')
    return None if v is None or v.strip() == '' else v.strip().lower() in _TRUE


def demo_mode() -> bool:
    req = _requested()
    if req is None:
        return flask_env() in ('development', 'testing') and not firebase_configured()
    return req


def demo_password() -> str:
    return os.getenv('DEMO_PASSWORD') or DEFAULT_DEMO_PASSWORD


def validate() -> None:
    """Raise DemoModeError for any unsafe combination. Cheap and idempotent."""
    if not demo_mode():
        return
    if firebase_configured():
        raise DemoModeError(
            'DEMO_MODE is on while Firebase credentials are configured. Demo accounts use a public password and must never '
            'share a database with real data. Set DEMO_MODE=false, or remove the Firebase credentials.')
    if flask_env() == 'production' and (os.getenv('ALLOW_DEMO_IN_PROD', '').strip().lower() not in _TRUE):
        raise DemoModeError(
            'Demo mode is not allowed in production without ALLOW_DEMO_IN_PROD=true. In production the app must use '
            'Firebase (set FIREBASE_CREDENTIALS_BASE64) and DEMO_MODE=false.')
