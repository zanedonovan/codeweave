package ledger

fun top(value: Int): Int = value + 1

fun fromWallet(w: Wallet): Int = w.pay(3)
fun fromPeer(p: Peer): Int = p.pay(4)
fun fromLabel(w: Wallet): Int = w.pay("label")
fun fromNew(seed: Int): Int = Wallet(seed).seed
fun fromTop(): Int = top(5)
fun held(w: Wallet): (Int) -> Int = w::pay
fun fields(w: Wallet): Int = w.seed
fun indirect(f: (Int) -> Int): Int = f(7)
fun unicode(w: Wallet): Int { val label = "😀"; return w.pay(label.length) }
