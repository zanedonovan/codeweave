from ledger import settle_invoice, Ledger, Peer, RATE

def direct(cents: int) -> int: return settle_invoice(cents)
def wrapped(cents: int) -> int: return (settle_invoice)(cents)
def captured(): return (settle_invoice)
def own(cents: int) -> int: return (Ledger.charge)(cents)
def peer(cents: int) -> int: return Peer.charge(cents)
def held(): return Ledger.charge
def rate(): return RATE
def utf(cents: int) -> int: text='💡'; return (Ledger.charge)(cents)
