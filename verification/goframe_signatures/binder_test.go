package ghttp

import (
	"context"
	"github.com/gogf/gf/v2/util/gmeta"
	"reflect"
	"testing"
)

type PingReq struct {
	Value      int
	gmeta.Meta `path:"/late"`
}
type ExplicitReq struct {
	Value int
	Meta  gmeta.Meta `path:"/named"`
}
type PointerReq struct {
	*gmeta.Meta `path:"/pointer"`
}
type WrongRequest struct{}
type PingRes struct{}
type TextRes string
type PtrRes *int
type Result struct{}
type AliasRes = string
type controller struct{}

func (*controller) Valid(context.Context, *PingReq) (*PingRes, error)            { return nil, nil }
func (*controller) Scalar(context.Context, *PingReq) (TextRes, error)            { return "", nil }
func (*controller) NamedPointer(context.Context, *PingReq) (PtrRes, error)       { return nil, nil }
func (*controller) hidden(context.Context, *PingReq) (*PingRes, error)           { return nil, nil }
func (*controller) NoResults(context.Context, *PingReq)                          {}
func (*controller) OneResult(context.Context, *PingReq) *PingRes                 { return nil }
func (*controller) WrongError(context.Context, *PingReq) (*PingRes, string)      { return nil, "" }
func (*controller) WrongName(context.Context, *PingReq) (*Result, error)         { return nil, nil }
func (*controller) Alias(context.Context, *PingReq) (AliasRes, error)            { return "", nil }
func (*controller) RequestName(context.Context, *WrongRequest) (*PingRes, error) { return nil, nil }
func (*controller) WrongInput(context.Context, PingReq) (*PingRes, error)        { return nil, nil }
func (*controller) WrongContext(int, *PingReq) (*PingRes, error)                 { return nil, nil }
func (*controller) Init(context.Context, *PingReq) (*PingRes, error)             { return nil, nil }

func TestCodeweaveSignature(t *testing.T) {
	owner := reflect.ValueOf(&controller{})
	server := &Server{}
	for _, tc := range []struct {
		name string
		want bool
	}{
		{"Valid", true}, {"Scalar", true}, {"NamedPointer", true}, {"NoResults", false}, {"OneResult", false},
		{"WrongError", false}, {"WrongName", false}, {"Alias", false}, {"RequestName", false},
		{"WrongInput", false}, {"WrongContext", false},
	} {
		t.Run(tc.name, func(t *testing.T) {
			info, err := server.checkAndCreateFuncInfo(owner.MethodByName(tc.name).Interface(), "", "", tc.name)
			if (err == nil && info.IsStrictRoute) != tc.want {
				t.Fatalf("binder=%v strict=%v", err, info.IsStrictRoute)
			}
		})
	}
	t.Run("private", func(t *testing.T) {
		if owner.MethodByName("hidden").IsValid() {
			t.Fatal("private visible")
		}
	})
	t.Run("lifecycle", func(t *testing.T) {
		if specialMethodNameInit != "Init" || specialMethodNameShut != "Shut" {
			t.Fatal("lifecycle names")
		}
	})
	for name, pair := range map[string]struct {
		req  interface{}
		want string
	}{
		"laterMeta": {&PingReq{}, "/late"}, "namedMeta": {&ExplicitReq{}, "/named"},
		"pointerMeta": {&PointerReq{}, ""},
	} {
		t.Run(name, func(t *testing.T) {
			if got := gmeta.Data(pair.req)["path"]; got != pair.want {
				t.Fatalf("metadata %q", got)
			}
		})
	}
}
