package app

import "example.invalid/cart/lib"

func Checkout(cents int) int { return lib.SettleInvoice(cents) }
func GetCalculator() func(int) int { return lib.SettleInvoice }
