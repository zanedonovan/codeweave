"""Finite source-qualified v2 policy identities and shared pure checks.

The typed auditors and reducer are separate; this module establishes no actual
receipt provenance or overall decision on its own.
"""
from hashlib import sha256
import json
import re

from semantic_policy import policy, key, need

SCHEMA = 'source-qualified-v2'
INTERFACE_SUITE_SHA = '0d0c1e3e000cdfac19a0ed9a2527d7fa58d200c78b7ca403b84373f482e0d117'
EVENT_SUITE_SHA = '98ba837918e0cfaacc08853f0cac1f3c5bab492f9122914bdf38a9418910e037'
SELECTOR_SHA = '363f20604b3dcf4b798f7e3e39a00680c2268e1e71e6f213a644aa64d8fbb8ea'
COMPILER_SHA = 'c6894af484f835334f63b216c52208e5004232752a6df52e2e1d55c3ca0a7a23'
FIXTURE_DRIVER_SHA = '004466ed9fc63e004e579389479551fb46bbb684185825c5faa29df4c5a9f3ea'
COMPILER_DRIVER_SHA = '930bf9d2166059843c450cf26359b71a7a0861fd69dea9d41b1cb26ca8c08c80'
EVENT_FILES = {
    'shop/OrderEvents.java': '04c7e9c71e6976325587dbce8c3e5ef50795ac3516b8b896a00bb9b5852cc166',
    'shop/OrderService.java': '85e6607f037688540ec7bd535484fb9bef7f2fa196380538a1b9194fc8946923',
    'shop/ShippingListener.java': 'd5ca8fe8d2ad86aab852ff211227f103db5311bfa67048d9f056113403b8d3cb',
    'shop/AuditListener.java': 'a149e346a11917ad6f819cb873b567b1b44b8fab1a631f8b87470b3556d46653',
    'shop/TxListener.java': 'dc653b3e34a2af28f129e77f3ffe6ca4fe4e64ae887a41abd7546bd92f21eb24',
    'shop/LegacyListener.java': '73a4878ae2bf27c4e04ce7dc73a741c536171ca7e4a1215def1b58ee544b00ed',
}
CORRECTED_FILES = {**EVENT_FILES,
    'shop/OrderEvents.java': 'ba2f7b8524d1ebeb272b8b013549bf2b068509c8ab33a29e61a53d56a09a02fb',
    'shop/DomainEvent.java': '2fdeb6fc2beb00d2576fefb37045306165f1c7494e6ecfb42145f3c1b46db822'}
EVENT_ID = ('synthesis-all-static.json', 'spring-event-synthesizer.test.ts',
    'bridges publishEvent(new X) to every listener form of X, ignoring unheard events and non-listeners', 'spring-event')
EVENT_MISSING = [['shop/OrderService.java', 'method', 'cancel', 9, 11], 'calls',
                 ['shop/LegacyListener.java', 'method', 'onApplicationEvent', 4, 5]]
INTERFACE_METADATA = {'synthesizedBy': 'interface-impl', 'dispatch': 'possible-virtual',
                      'evidence': 'declared-direct-implements', 'runtimeVerified': False}
ANNOTATED = {('shop/AuditListener.java', 'audit'), ('shop/ShippingListener.java', 'onShipped'),
             ('shop/TxListener.java', 'afterShipped')}



def same(actual, expected, message):
    need(key(actual) == key(expected), message)


def require_subject(observation, binary_sha, graph_sha, suite_sha):
    for value in (binary_sha, graph_sha):
        need(isinstance(value, str) and re.fullmatch('[a-f0-9]{64}', value), 'invalid executable identity')
    same(observation['subject'], {'binary_sha256': binary_sha, 'graph_sha256': graph_sha,
          'suite_sha256': suite_sha, 'selector_sha256': SELECTOR_SHA}, 'subject changed')


def interface_plan():
    return next(row for row in policy() if row['id'] == 'spring-override')


def same_inventory(actual, expected, message):
    same(sorted(map(key, actual)), sorted(map(key, expected)), message)


def authenticated_compiler(receipt_bytes):
    """Only the pinned actual compiler result is accepted in this first rule.

    This is source/API-bound, not a native graph subject measurement. A new
    compiler receipt must be independently reviewed before updating the policy.
    """
    need(sha256(receipt_bytes).hexdigest() == COMPILER_SHA, 'unreviewed compiler receipt')
    doc = json.loads(receipt_bytes)
    same(doc['source_sha256'], EVENT_SUITE_SHA, 'compiler suite changed')
    same(doc['driver_sha256'], COMPILER_DRIVER_SHA, 'compiler driver changed')
    same(doc['fixture_driver_sha256'], FIXTURE_DRIVER_SHA, 'compiler fixture driver changed')
    same(doc['outcomes']['literal'], {'ok': False, 'diagnostics': [
        'LegacyListener.java:3:53: compiler.err.not.within.bounds: shop.OrderCancelledEvent, E', '1 error']}, 'wrong compiler rejection')
    for name in ('annotated_pojo', 'subtype'):
        same(doc['outcomes'][name], {'ok': True, 'diagnostics': []}, 'corrected source did not compile')
    return COMPILER_SHA


def event_pairs(reference):
    need(len(reference) == 4 and len(set(map(key, reference))) == 4, 'wrong event reference inventory')
    hits = []
    for pair in reference:
        if key(pair) == key(EVENT_MISSING):
            continue
        a, kind, b = pair
        same(a, ['shop/OrderService.java', 'method', 'ship', 5, 8], 'wrong event publisher')
        need(kind == 'calls' and b[1] == 'method' and (b[0], b[2]) in ANNOTATED, 'wrong annotated target')
        need(b[3:] == [4, 5], 'annotated declaration range changed')
        hits.append((b[0], b[2]))
    need(set(hits) == ANNOTATED and len(hits) == 3, 'missing exact annotated targets')
