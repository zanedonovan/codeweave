{ pkgs, args, ... }:
let
  curried = x: y: pkgs.combine x y;
  single = { z ? true, ... }@attrs: curried attrs z;
  imported = import (./config.nix);
  notFile = import args;
in rec {
  inherit curried;
  inherit (args) hello world;
  nested.build = a: let b = pkgs.callPackage ../pkg { }; in b;
  linux.modules = [ ./hardware.nix ../common args ./profiles/${args.host} ];
  generated = pkgs.callPackages "./suite" { };
  ignored = pkgs.callPackage args {};
  message = "🚀 import ./never.nix"; unicode = builtins.import "./quoted.nix";
  flags = (curried a) b;
}
