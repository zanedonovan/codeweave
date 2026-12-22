package app

import (
	pb "example.test/ledger/bankpb"
	handlers "example.test/ledger/keeper"
	"google.golang.org/grpc"
)

func Wire() *grpc.Server {
	registrar := grpc.NewServer()
	pb.RegisterMsgServer(registrar, &handlers.Server{})
	return registrar
}
