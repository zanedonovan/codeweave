package keeper

import (
	"context"
	pb "example.test/ledger/bankpb"
)

type Server struct{ pb.UnimplementedMsgServer }

func (s *Server) Send(ctx context.Context, req *pb.Transfer) (*pb.Receipt, error) {
	return &pb.Receipt{Label: "single:" + req.Label}, nil
}

func (s *Server) MultiSend(ctx context.Context, req *pb.Transfer) (*pb.Receipt, error) {
	return &pb.Receipt{Label: "multi:" + req.Label}, nil
}
