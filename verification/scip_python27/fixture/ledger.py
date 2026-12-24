def settle_invoice(cents: int) -> int: return settle_invoice(cents - 1) if cents else 0

class Ledger:
    @staticmethod
    def charge(cents: int) -> int: return cents + 1

class Peer:
    @staticmethod
    def charge(cents: int) -> int: return cents + 2

RATE = 3
