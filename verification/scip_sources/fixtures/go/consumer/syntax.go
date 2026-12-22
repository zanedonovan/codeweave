package app

func Identity[T any](value T) T { return value }
func Scalar(value int) int { return value }
func TypedCall() int { return Identity[int](1) }
func CommentCall() int { return Scalar /* note */ (1) }
func WrappedCall() int { return (Scalar)(1) }
func Capture() func(int) int { return Scalar }
