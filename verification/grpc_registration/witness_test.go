package app_test

import (
	"bytes"
	"encoding/binary"
	"fmt"
	"google.golang.org/grpc/codes"
	"net/http"
	"net/http/httptest"
	"os"
	"testing"

	"example.test/ledger/app"
	pb "example.test/ledger/bankpb"
	"google.golang.org/protobuf/proto"
)

// Exercise the actual registered server/descriptor through its HTTP/2 handler.
// An in-memory recorder replaces the socket. Nothing listens or dials.
func TestRegisteredUnary(t *testing.T) {
	srv := app.Wire()
	defer srv.Stop()
	info, ok := srv.GetServiceInfo()["ledger.bank.v1.Msg"]
	mode := os.Getenv("GRPC_WITNESS_MODE")
	switch mode {
	case "absent":
		if ok {
			t.Fatalf("unexpected service: %#v", info)
		}
	case "mutated":
		if !ok || len(info.Methods) != 0 {
			t.Fatalf("expected empty mutated method table: %#v", info)
		}
	case "":
		if !ok || len(info.Methods) != 2 {
			t.Fatalf("missing registered service: %#v", info)
		}
	default:
		t.Fatalf("unknown witness mode %q", mode)
	}
	for rpc, want := range map[string]string{"Send": "single:receipt", "MultiSend": "multi:receipt"} {
		msg, err := proto.Marshal(&pb.Transfer{Label: "receipt"})
		if err != nil {
			t.Fatal(err)
		}
		frame := make([]byte, 5+len(msg))
		binary.BigEndian.PutUint32(frame[1:5], uint32(len(msg)))
		copy(frame[5:], msg)
		rq := httptest.NewRequest(http.MethodPost, "https://unused.invalid/ledger.bank.v1.Msg/"+rpc, bytes.NewReader(frame))
		rq.Proto = "HTTP/2.0"
		rq.ProtoMajor = 2
		rq.ProtoMinor = 0
		rq.Header.Set("Content-Type", "application/grpc")
		rq.Header.Set("TE", "trailers")
		rec := httptest.NewRecorder()
		srv.ServeHTTP(rec, rq)
		resp := rec.Result()
		if mode != "" {
			gs := resp.Trailer.Get("Grpc-Status")
			if gs == "" {
				gs = resp.Header.Get("Grpc-Status")
			}
			if resp.StatusCode != 200 || gs != fmt.Sprint(int(codes.Unimplemented)) {
				t.Fatalf("unexpected absent RPC: %v %v %v", resp.StatusCode, resp.Trailer, resp.Header)
			}
			fmt.Printf("%s %s Unimplemented\n", mode, rpc)
			continue
		}
		raw := rec.Body.Bytes()
		if resp.StatusCode != 200 || resp.Trailer.Get("Grpc-Status") != "0" || len(raw) < 5 || raw[0] != 0 || int(binary.BigEndian.Uint32(raw[1:5])) != len(raw)-5 {
			t.Fatalf("%v %v %x", resp.StatusCode, resp.Trailer, raw)
		}
		var result pb.Receipt
		if err := proto.Unmarshal(raw[5:], &result); err != nil || result.Label != want {
			t.Fatalf("got=%v want=%q err=%v", &result, want, err)
		}
		fmt.Printf("registered %s %s\n", rpc, result.Label)
	}
}
