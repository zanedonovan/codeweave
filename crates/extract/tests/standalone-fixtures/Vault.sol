pragma solidity ^0.8.20;
import {Root as OldRoot} from "./Root.sol";
type Amount is uint256;
uint constant LIMIT = 9;
/// Contract docs.
interface Listener { function changed(uint x) external; }
contract Vault is OldRoot, Listener {
  struct Entry { uint amount; address who; }
  enum State { Empty, Ready }
  event Added(address indexed who, uint amount);
  error Bad(uint amount);
  uint private value;
  modifier onlyOwner() { _; }
  constructor(uint start) { value = start; }
  function deposit(uint amount) public payable onlyOwner returns(uint sum) {
    if (amount == 0) revert Bad(amount);
    emit Added(msg.sender, amount);
    Listener(msg.sender).changed(amount);
    return helper(amount);
  }
  fallback() external payable {}
  receive() external payable {}
}
library Utils { function doubleIt(uint v) internal pure returns (uint) { return v + v; } }
function helper(uint amount) pure returns (uint) { return Utils.doubleIt(amount); }
