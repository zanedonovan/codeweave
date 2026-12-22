program Controls;
type
  TThing = class
    public
      procedure Hook;
  end;
procedure TThing.Hook;
begin
  RegisterHandler(Hook);
  OnFire := @Hook;
  Other.Field := Counter;
  Other.Factory().Go;
  NewFactory().Zero();
  Test.Run();
end;
procedure Local(const P: Integer);
begin
  Called(P);
end;
begin
  Local(4);
end.
