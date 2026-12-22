pragma solidity ^0.8.20;
contract MyToken is ERC20, Ownable {
    constructor(address o) ERC20("Tok", "TOK") Ownable(o) {}
    function grab(bytes32 r) external onlyRole(ADMIN_ROLE) returns (uint256) { return 1; }
}
