package invocations

type Token int
type Wallet struct{}

func (Wallet) Pay(x int) int { return x }

func Value[T any](x T) T       { return x }
func Scalar(x int) int         { return x }
func Take(f func(int) int) int { return f(0) }

func Typed() int                 { return Value[Token](1).Number() }
func (x Token) Number() int      { return int(x) }
func Commented() int             { return Scalar /* interstitial */ (1) }
func Wrapped() int               { return (Scalar)(1) }
func Method(w Wallet) int        { return (w.Pay)(1) }
func Capture() func(int) int     { return Scalar }
func Instantiate() func(int) int { return Value[int] }
func Pass() int                  { return Take(Scalar) }

var Callbacks = []func(int) int{Scalar}
var Callback = Scalar

func Indirect() int  { return Callbacks[0](1) + Callback(1) }
func Convert() Token { return Token(4) }
