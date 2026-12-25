package ledger

func Direct() int { return Scalar(1) }
func Wrapped() int { return (Scalar)(1) }
func WalletCall(w Wallet) int { return (w.Pay)(1) }
func PeerCall(p Peer) int { return p.Pay(1) }
func InterfaceCall(p Payer) int { return p.Pay(1) }
func Held(w Wallet) func(int) int { return w.Pay }
func Capture() func(int) int { return Scalar }
func Arg() int { return Take(Scalar) }
func Convert() Token { return Token(Rate) }
func Indirect() int { return Callback(1) }
func Local() int { Scalar := func(x int) int {return x}; return Scalar(1) }
