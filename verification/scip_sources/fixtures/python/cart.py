from ledger import settle_invoice

def checkout(cents: int) -> int:
    return settle_invoice(cents)

def get_calculator():
    return settle_invoice
