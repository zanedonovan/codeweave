unit Test;
interface
type
  TObj = class
  public
    procedure DoWork;
  end;
implementation
procedure TObj.DoWork;
begin
  WriteLn('hello');
end;
end.