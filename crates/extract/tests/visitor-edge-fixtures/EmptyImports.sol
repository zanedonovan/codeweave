pragma solidity ^0.8.20;
import "";
abstract contract A {
    function foo() public virtual;
}
contract B is Namespace.A {
    uint internal x;
    function foo() public override { super.foo(); this.foo(); }
}
