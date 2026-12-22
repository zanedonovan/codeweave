// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import {IERC20} from "@openzeppelin/contracts/token/ERC20/IERC20.sol";

interface IVault {
    function deposit(uint256 amount) external returns (bool);
    event Deposited(address indexed user, uint256 amount);
}

library SafeMath {
    function add(uint256 a, uint256 b) internal pure returns (uint256) {
        return a + b;
    }
}

contract Vault is IVault {
    using SafeMath for uint256;

    enum Status { Active, Frozen, Closed }

    struct UserInfo {
        uint256 balance;
        uint256 lastDeposit;
    }

    IERC20 public immutable token;
    mapping(address => UserInfo) public users;
    address public owner;

    event Withdrawn(address indexed user, uint256 amount);
    error NotOwner();

    modifier onlyOwner() {
        if (msg.sender != owner) revert NotOwner();
        _;
    }

    constructor(address _token) {
        token = IERC20(_token);
        owner = msg.sender;
    }

    function deposit(uint256 amount) external override returns (bool) {
        users[msg.sender].balance = users[msg.sender].balance.add(amount);
        emit Deposited(msg.sender, amount);
        return true;
    }

    function withdraw(uint256 amount) external onlyOwner {
        emit Withdrawn(msg.sender, amount);
    }
}
