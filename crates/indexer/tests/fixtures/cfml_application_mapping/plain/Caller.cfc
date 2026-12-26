component {
  function localCall(required Local receiver) {
    return receiver.handle();
  }
  function dottedCall(required plain.Local receiver) {
    return receiver.handle();
  }
}
