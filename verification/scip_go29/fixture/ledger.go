package ledger

type Wallet struct{}
type Peer struct{}
type Payer interface { Pay(int) int }
type Token int

func (w Wallet) Pay(x int) int { if x == 0 { return 1 }; return w.Pay(x-1) }
func (Peer) Pay(x int) int { return x + 2 }
func Scalar(x int) int { if x == 0 { return 1 }; return Scalar(x-1) }
func Take(f func(int) int) int { return f(0) }
const Rate = 3
var Callback = Scalar
