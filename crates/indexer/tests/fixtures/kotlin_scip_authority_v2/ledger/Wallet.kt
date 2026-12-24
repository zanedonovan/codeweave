package ledger

class Wallet(val seed: Int) {
    fun pay(value: Int): Int = if (value <= 0) seed else pay(value - 1)
    fun pay(label: String): Int = seed + label.length
}
