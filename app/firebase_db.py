import os
import uuid
import sys
import json
import base64
import logging
from unittest.mock import MagicMock

# CRITICAL protobuf setting before google imports
os.environ['PROTOCOL_BUFFERS_PYTHON_IMPLEMENTATION'] = 'python'

logger = logging.getLogger(__name__)

import time
import random
import copy
import threading
from datetime import datetime
from typing import Any


def _freeze_cache_key(val):
    if hasattr(val, 'field_path') and hasattr(val, 'op_string'):
        return ('filter', str(val.field_path), str(val.op_string), _freeze_cache_key(getattr(val, 'value', None)))
    if isinstance(val, (list, tuple)):
        return tuple(_freeze_cache_key(v) for v in val)
    if isinstance(val, dict):
        return tuple(sorted((str(k), _freeze_cache_key(v)) for k, v in val.items()))
    return val


class CachedDocumentSnapshot:
    """Thread-safe in-memory snapshot backed by a cached dict copy."""
    def __init__(self, doc_id, data, exists, reference):
        self.id = str(doc_id)
        self._data = copy.deepcopy(data) if (exists and data is not None) else None
        self.exists = bool(exists)
        self.reference = reference

    def to_dict(self):
        return copy.deepcopy(self._data) if self.exists and self._data is not None else None

    def get(self, field_path):
        if not self.exists or self._data is None:
            return None
        cur = self._data
        for part in str(field_path).split('.'):
            if isinstance(cur, dict) and part in cur:
                cur = cur[part]
            else:
                return None
        return copy.deepcopy(cur)


class CachedDocumentReference:
    """Wraps Firestore DocumentReference with collection-level invalidation on writes."""
    def __init__(self, collection_wrapper, raw_ref, doc_id):
        self._col = collection_wrapper
        self._raw_ref = raw_ref
        self.id = str(doc_id)

    def get(self, *args, **kwargs):
        if args or kwargs:
            snap = self._raw_ref.get(*args, **kwargs)
            return CachedDocumentSnapshot(snap.id, snap.to_dict(), snap.exists, self)
        cached = self._col._client._get_cached_doc(self._col.name, self.id, self)
        if cached is not None:
            return cached
        snap = self._raw_ref.get()
        wrapped = CachedDocumentSnapshot(snap.id, snap.to_dict(), snap.exists, self)
        self._col._client._store_cached_doc(self._col.name, self.id, wrapped)
        return wrapped

    def set(self, data, merge=False):
        res = self._raw_ref.set(data, merge=merge)
        self._col.invalidate()
        return res

    def update(self, data):
        res = self._raw_ref.update(data)
        self._col.invalidate()
        return res

    def delete(self):
        res = self._raw_ref.delete()
        self._col.invalidate()
        return res

    def __getattr__(self, name):
        return getattr(self._raw_ref, name)


class CachedQuery:
    """Wraps Firestore Query / CollectionReference to serve repeated reads from cache."""
    def __init__(self, collection_wrapper, raw_query, signature=()):
        self._col = collection_wrapper
        self._raw_query = raw_query
        self._signature = signature

    def where(self, *args, **kwargs):
        raw_next = self._raw_query.where(*args, **kwargs)
        sig_part = ('where', _freeze_cache_key(args), _freeze_cache_key(kwargs))
        return CachedQuery(self._col, raw_next, self._signature + (sig_part,))

    def limit(self, n):
        raw_next = self._raw_query.limit(n)
        return CachedQuery(self._col, raw_next, self._signature + (('limit', n),))

    def order_by(self, *args, **kwargs):
        raw_next = self._raw_query.order_by(*args, **kwargs)
        return CachedQuery(self._col, raw_next, self._signature + (('order_by', _freeze_cache_key(args), _freeze_cache_key(kwargs)),))

    def stream(self, *args, **kwargs):
        if args or kwargs:
            snaps = []
            for s in self._raw_query.stream(*args, **kwargs):
                ref = CachedDocumentReference(self._col, s.reference, s.id)
                snaps.append(CachedDocumentSnapshot(s.id, s.to_dict(), s.exists, ref))
            return iter(snaps)

        cached = self._col._client._get_cached_query(self._col.name, self._signature, self._col)
        if cached is not None:
            return iter(cached)

        snaps = []
        for s in self._raw_query.stream():
            ref = CachedDocumentReference(self._col, s.reference, s.id)
            snaps.append(CachedDocumentSnapshot(s.id, s.to_dict(), s.exists, ref))
        self._col._client._store_cached_query(self._col.name, self._signature, snaps)
        return iter(snaps)

    def get(self, *args, **kwargs):
        return list(self.stream(*args, **kwargs))

    def __getattr__(self, name):
        return getattr(self._raw_query, name)


class CachedCollectionReference(CachedQuery):
    """Wraps Firestore CollectionReference with short-TTL read cache & write invalidation."""
    def __init__(self, client, raw_col, name):
        self._client = client
        self.name = name
        super().__init__(self, raw_col, ())

    def document(self, doc_id=None):
        raw_ref = self._raw_query.document() if doc_id is None else self._raw_query.document(str(doc_id))
        return CachedDocumentReference(self, raw_ref, raw_ref.id)

    def add(self, data):
        ts, raw_ref = self._raw_query.add(data)
        self.invalidate()
        return (ts, CachedDocumentReference(self, raw_ref, raw_ref.id))

    def invalidate(self):
        self._client.invalidate_collection(self.name)


class CachedFirestoreClient:
    """Short-TTL read cache over Google Cloud Firestore with immediate write invalidation."""
    def __init__(self, raw_client, ttl_seconds=None):
        self._raw = raw_client
        self._ttl = float(ttl_seconds if ttl_seconds is not None else os.getenv('FIRESTORE_CACHE_TTL', '60'))
        self._lock = threading.RLock()
        self._versions = {}
        self._query_cache = {}
        self._doc_cache = {}
        self._full_scans = {}

    def collection(self, name):
        return CachedCollectionReference(self, self._raw.collection(name), str(name))

    def invalidate_collection(self, name):
        with self._lock:
            self._versions[name] = self._versions.get(name, 0) + 1
            self._full_scans.pop(name, None)

    def _ver(self, col_name):
        return self._versions.get(col_name, 0)

    def _get_cached_query(self, col_name, signature, col_wrapper):
        now = time.monotonic()
        with self._lock:
            ver = self._ver(col_name)
            entry = self._query_cache.get((col_name, signature))
            if entry and entry[0] == ver and now < entry[1]:
                return [
                    CachedDocumentSnapshot(d_id, data, exists, CachedDocumentReference(col_wrapper, raw_ref, d_id))
                    for d_id, data, exists, raw_ref in entry[2]
                ]
        return None

    def _store_cached_query(self, col_name, signature, snaps):
        expires = time.monotonic() + self._ttl
        with self._lock:
            ver = self._ver(col_name)
            records = [(s.id, copy.deepcopy(s._data), s.exists, s.reference._raw_ref) for s in snaps]
            self._query_cache[(col_name, signature)] = (ver, expires, records)
            if signature == ():
                self._full_scans[col_name] = (
                    ver,
                    expires,
                    {d_id: (data, exists, raw_ref) for d_id, data, exists, raw_ref in records}
                )

    def _get_cached_doc(self, col_name, doc_id, doc_ref):
        now = time.monotonic()
        with self._lock:
            ver = self._ver(col_name)
            full = self._full_scans.get(col_name)
            if full and full[0] == ver and now < full[1]:
                hit = full[2].get(doc_id)
                if hit is not None:
                    return CachedDocumentSnapshot(doc_id, hit[0], hit[1], doc_ref)
                return CachedDocumentSnapshot(doc_id, None, False, doc_ref)
            entry = self._doc_cache.get((col_name, doc_id))
            if entry and entry[0] == ver and now < entry[1]:
                return CachedDocumentSnapshot(doc_id, entry[2], entry[3], doc_ref)
        return None

    def _store_cached_doc(self, col_name, doc_id, snap):
        expires = time.monotonic() + self._ttl
        with self._lock:
            ver = self._ver(col_name)
            self._doc_cache[(col_name, doc_id)] = (ver, expires, copy.deepcopy(snap._data), snap.exists)

    def __getattr__(self, name):
        return getattr(self._raw, name)

class MockDocumentSnapshot:
    def __init__(self, doc_id, data, exists, reference):
        self.id = str(doc_id)
        self._data = copy.deepcopy(data) if data is not None else {}
        self.exists = exists
        self.reference = reference

    def to_dict(self):
        return copy.deepcopy(self._data) if self.exists else None

class MockDocumentReference:
    def __init__(self, collection, doc_id):
        self._collection = collection
        self.id = str(doc_id)

    def get(self):
        exists = self.id in self._collection._docs
        data = self._collection._docs.get(self.id)
        return MockDocumentSnapshot(self.id, data, exists, self)

    def set(self, data, merge=False):
        d = copy.deepcopy(data)
        if merge and self.id in self._collection._docs:
            self._collection._docs[self.id].update(d)
        else:
            self._collection._docs[self.id] = d

    def update(self, data):
        if self.id not in self._collection._docs:
            try:
                from google.cloud.exceptions import NotFound
                raise NotFound(f"No document to update: {self.id}")
            except ImportError:
                raise KeyError(f"No document to update: {self.id}")
        self._collection._docs[self.id].update(copy.deepcopy(data))

    def delete(self):
        self._collection._docs.pop(self.id, None)

class MockQuery:
    def __init__(self, collection, filters=None, limit_num=None, order_field=None, order_desc=False):
        self._collection = collection
        self._filters = filters or []
        self._limit_num = limit_num
        self._order_field = order_field
        self._order_desc = order_desc

    def where(self, field_path=None, op_string=None, value=None, filter=None):
        new_filters = list(self._filters)
        if field_path is not None and op_string is not None:
            new_filters.append((field_path, op_string, value))
        elif filter is not None:
            new_filters.append((getattr(filter, 'field_path', ''), getattr(filter, 'op_string', '=='), getattr(filter, 'value', None)))
        return MockQuery(self._collection, new_filters, self._limit_num, self._order_field, self._order_desc)

    def limit(self, n):
        return MockQuery(self._collection, self._filters, n, self._order_field, self._order_desc)

    def order_by(self, field, direction=None):
        desc = (direction == 'DESCENDING' or str(direction).lower() == 'desc')
        return MockQuery(self._collection, self._filters, self._limit_num, field, desc)

    def _matches(self, doc_data):
        for field, op, val in self._filters:
            actual = doc_data.get(field)
            if op == '==':
                if actual != val and str(actual) != str(val):
                    return False
            elif op == '!=':
                if actual == val or str(actual) == str(val):
                    return False
            elif op == 'in':
                if val is None or actual not in val:
                    return False
            elif op == '>=':
                if actual is None or actual < val:
                    return False
            elif op == '<=':
                if actual is None or actual > val:
                    return False
            elif op == '>':
                if actual is None or actual <= val:
                    return False
            elif op == '<':
                if actual is None or actual >= val:
                    return False
        return True

    def get(self):
        return list(self.stream())

    def stream(self):
        results = []
        for doc_id, data in list(self._collection._docs.items()):
            if self._matches(data):
                results.append(MockDocumentSnapshot(doc_id, data, True, MockDocumentReference(self._collection, doc_id)))
        if self._order_field:
            results.sort(key=lambda s: s.to_dict().get(self._order_field, '') or '', reverse=self._order_desc)
        if self._limit_num is not None:
            results = results[:self._limit_num]
        return iter(results)

def _new_doc_id() -> str:
    """Unique id for the in-memory demo database. The millisecond prefix keeps ids roughly time-ordered; the uuid suffix
    makes collisions impossible (the old random 100-999 suffix collided when records were created within the same
    millisecond, and the second record silently overwrote the first)."""
    return f"doc_{int(time.time() * 1000)}_{uuid.uuid4().hex[:12]}"


class MockCollectionReference(MockQuery):
    def __init__(self, name, db=None):
        self.name = name
        self._docs = {}
        self._db = db
        self._client = db
        super().__init__(self)

    def document(self, doc_id=None):
        if not doc_id:
            doc_id = _new_doc_id()
        return MockDocumentReference(self, str(doc_id))

    def add(self, data):
        doc_id = _new_doc_id()
        ref = self.document(doc_id)
        ref.set(data)
        now_ts = datetime.utcnow()
        return (now_ts, ref)

class InMemoryFirestore:
    """In-memory demo database. Construction is side-effect free; call load_demo_data() AFTER the instance has been
    published as the global client (see get_db). Seeding inside __init__ used to call get_db() again, which built
    another instance, and so on until the recursion limit (hundreds of redundant seed runs on every start)."""
    def __init__(self):
        self._collections = {}

    def collection(self, name):
        if name not in self._collections:
            self._collections[name] = MockCollectionReference(name, db=self)
        return self._collections[name]

    def load_demo_data(self):
        # Default settings
        self.collection('settings').document('general').set({
            "hotel_name": "Nur-e-Haya Luxury Palace",
            "currency": "INR",
            "phone": "+91 98765 43210",
            "email": "concierge@nur-e-haya.com",
            "tax_rate": 18
        })

        # Default promo codes
        promos = [
            {"code": "ROYAL50", "discount_percent": 50, "is_active": True},
            {"code": "WELCOME10", "discount_percent": 10, "is_active": True},
            {"code": "MEMBER20", "discount_percent": 20, "is_active": True},
        ]
        p_col = self.collection('promo_codes')
        for p in promos:
            p_col.document(p['code']).set(p)

        # Default facilities
        facs = [
            {"name": "Royal Ayur Spa", "category": "Wellness", "price": 2500, "status": "active"},
            {"name": "Infinity Pool", "category": "Recreation", "price": 1000, "status": "active"},
        ]
        f_col = self.collection('facilities')
        for i, f in enumerate(facs, 1):
            f_col.document(f"fac_{i}").set(f)

        # Seed 150+ menu items, 40+ rooms, 24 tables via data_seeder
        try:
            from data_seeder import seed_all_data
            seed_all_data(db_client=self)
        except Exception as e:
            logger.warning(f"Error seeding mock database: {e}")

        # Seed standard users for all roles
        try:
            from app.auth.routes import init_seed_users
            init_seed_users()
        except Exception as e:
            logger.warning(f"Error seeding default users: {e}")

_db: Any = None
_db_lock = threading.Lock()


def get_db():
    """Return the Firestore client, creating it on first use (thread-safe).

    * Firebase credentials configured  -> real Firestore. If it cannot be initialised the app FAILS; it never falls
      back to the demo database (that would silently expose public demo accounts).
    * No credentials                   -> in-memory demo database, only when demo mode is allowed (app/demo_mode.py).
    """
    global _db
    if _db is not None:
        return _db
    with _db_lock:
        if _db is not None:
            return _db
        from app import demo_mode as dm
        dm.validate()

        if dm.firebase_configured():
            try:
                import firebase_admin
                from firebase_admin import credentials, firestore

                firebase_creds_path = os.getenv('FIREBASE_CREDENTIALS_PATH', 'firebase-credentials.json')
                firebase_creds_json = os.getenv('FIREBASE_CREDENTIALS_JSON')
                firebase_creds_base64 = os.getenv('FIREBASE_CREDENTIALS_BASE64')
                if os.path.exists(firebase_creds_path):
                    cred = credentials.Certificate(firebase_creds_path)
                elif firebase_creds_json:
                    cred = credentials.Certificate(json.loads(firebase_creds_json))
                else:
                    cred = credentials.Certificate(json.loads(base64.b64decode(firebase_creds_base64).decode('utf-8')))
                if not firebase_admin._apps:
                    firebase_admin.initialize_app(cred)
                _db = CachedFirestoreClient(firestore.client())
                logger.info("Firebase Firestore initialized (app/firebase_db.py)")
            except Exception as e:
                logger.error(f"Firebase initialization failed: {e}")
                raise RuntimeError(
                    "Firebase credentials are configured but Firestore could not be initialised. Refusing to fall back "
                    "to the in-memory demo database. Fix the credentials or unset them.") from e
            return _db

        if not dm.demo_mode():
            raise RuntimeError(
                "No Firebase credentials found and demo mode is off. Provide FIREBASE_CREDENTIALS_BASE64 / _JSON / _PATH, "
                "or set DEMO_MODE=true for the in-memory demo database (development only).")

        logger.warning("DEMO MODE: using the in-memory demo database. Data is temporary and per process.")
        if int(os.getenv('WEB_CONCURRENCY', '1') or 1) > 1:
            logger.warning("DEMO MODE with WEB_CONCURRENCY>1: each worker has its own separate in-memory data.")
        db = InMemoryFirestore()
        _db = db            # publish first, so anything seeded below that calls get_db() gets THIS instance
        db.load_demo_data()
        return _db


# Collection Helper Functions
def get_collection(name: str):
    return get_db().collection(name)

def users_col(): return get_collection('users')
def otp_codes_col(): return get_collection('otp_codes')
def rooms_col(): return get_collection('rooms')
def bookings_col(): return get_collection('bookings')
def menu_col(): return get_collection('menu_items')
def orders_col(): return get_collection('orders')
def service_requests_col(): return get_collection('service_requests')
def tasks_col(): return get_collection('tasks')
def housekeeping_tasks_col(): return get_collection('housekeeping_tasks')
def laundry_tasks_col(): return get_collection('laundry_tasks')
def maintenance_tickets_col(): return get_collection('maintenance_tickets')
def maintenance_orders_col(): return get_collection('maintenance_orders')
def assets_col(): return get_collection('assets')
def concierge_requests_col(): return get_collection('concierge_requests')
def transactions_col(): return get_collection('transactions')
def invoices_col(): return get_collection('invoices')
def qr_payments_col(): return get_collection('qr_payments')
def refunds_col(): return get_collection('refunds')
def inventory_col(): return get_collection('inventory')
def banquet_bookings_col(): return get_collection('banquet_bookings')
def catering_packages_col(): return get_collection('catering_packages')
def spa_bookings_col(): return get_collection('spa_bookings')
def pool_bookings_col(): return get_collection('pool_bookings')
def gym_bookings_col(): return get_collection('gym_bookings')
def visitor_logs_col(): return get_collection('visitor_logs')
def security_incidents_col(): return get_collection('security_incidents')
def parking_records_col(): return get_collection('parking_records')
def reviews_col(): return get_collection('reviews')
def newsletter_col(): return get_collection('newsletter_subscribers')
def promo_codes_col(): return get_collection('promo_codes')
def loyalty_points_log_col(): return get_collection('loyalty_points_log')
def notifications_col(): return get_collection('notifications')
def announcements_col(): return get_collection('announcements')
def audit_logs_col(): return get_collection('audit_logs')
def settings_col(): return get_collection('settings')
def night_audits_col(): return get_collection('night_audits')
def facilities_col(): return get_collection('facilities')
def lost_found_col(): return get_collection('lost_found')
def linen_col(): return get_collection('linen')
def restaurant_tables_col(): return get_collection('restaurant_tables')
def mini_bar_orders_col(): return get_collection('mini_bar_orders')
def invites_col(): return get_collection('invites')
def staff_invites_col(): return invites_col()
def password_resets_col(): return get_collection('password_resets')
def logs_col(): return get_collection('logs')
def chat_history_col(): return get_collection('chat_history')


def resolve_room_doc(room_identifier):
    """
    Resolves any room identifier (canonical ID, flat_code, number, etc.) to the
    single canonical room document snapshot/reference.
    Eliminates the duplicate-document ambiguity (Part 0.1).
    """
    if not room_identifier:
        return None

    col = rooms_col()
    r_str = str(room_identifier).strip()

    # 1. Direct document ID lookup
    doc = col.document(r_str).get()
    if doc.exists:
        return doc

    # 2. Try prefixed canonical patterns (e.g. 'rm_HW-101', 'rm_101')
    candidates = [
        f"rm_{r_str}",
        f"room_{r_str}"
    ]
    for c in candidates:
        d = col.document(c).get()
        if d.exists:
            return d

    # 3. Query by fields: flat_code, number, flat_no, id
    for f in ['flat_code', 'number', 'flat_no', 'id']:
        matches = list(col.where(f, '==', r_str).limit(1).get())
        if matches and matches[0].exists:
            return matches[0]

    # 4. If numeric part was passed, try matching number
    num_part = ''.join(filter(str.isdigit, r_str))
    if num_part and num_part != r_str:
        matches = list(col.where('number', '==', num_part).limit(1).get())
        if matches and matches[0].exists:
            return matches[0]

    return None


def resolve_menu_item_doc(item_id):
    """
    Resolves menu item identifier (e.g. 'item_1', 'item_001', numeric '1')
    to its canonical document snapshot. (Part 0.3)
    """
    if not item_id:
        return None
    col = menu_col()
    i_str = str(item_id).strip()

    # 1. Direct document lookup
    doc = col.document(i_str).get()
    if doc.exists:
        return doc

    # 2. Try unpadded and zero-padded variants
    num_part = ''.join(filter(str.isdigit, i_str))
    if num_part:
        val = int(num_part)
        for variant in [f"item_{val}", f"item_{val:03d}", f"item_{val:02d}"]:
            d = col.document(variant).get()
            if d.exists:
                return d

    # 3. Field query
    for f in ['id', 'name']:
        matches = list(col.where(f, '==', i_str).limit(1).get())
        if matches and matches[0].exists:
            return matches[0]

    return None

