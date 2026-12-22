unit Wiring;
interface
type
  TThing = class
    public
      procedure Hook;
      procedure Work;
  end;
implementation
procedure TThing.Hook;
begin
end;
procedure TThing.Work;
begin
  RegisterHandler(@Hook);
  OnFire := Hook;
  Sink(UnknownVariable);
  TThing.Factory().Go();
  X := Self.Field;
  Other.Free;
end;
end.
