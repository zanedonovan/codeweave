# Executes a GENERATED formula's own Ruby branches, not a Homebrew installation.
# The pinned Homebrew Formula#fetch is an empty post-unpack dependency hook.
# No command or network request is performed by this contract harness.
class Formula
  class << self
    def desc(*) = nil
    def homepage(*) = nil
    def version(*) = nil
    def license(*) = nil
    def url(*) = nil
    def sha256(*) = nil
    def depends_on(*) = nil
    def deny_network_access! = nil
    def test(*) = nil
    def head(&block) = class_eval(&block)
    alias on_macos head
    alias on_linux head
    alias on_arm head
    alias on_intel head
  end

  attr_reader :events

  def initialize(head:)
    @head = head
    @events = []
  end

  def build = self
  def head? = @head
  def std_cargo_fetch_args = ["--locked"]
  def std_cargo_args(path:) = ["--path", path, "--offline"]
  def system(*args) = @events << [:command, *args]
  def bin = @bin ||= InstallTarget.new(:bin, events)
  def pkgshare = @share ||= InstallTarget.new(:pkgshare, events)

  class InstallTarget
    def initialize(where, events)
      @where = where
      @events = events
    end

    def install(*items) = @events << [@where, :install, *items]
    def install_symlink(links) = @events << [@where, :symlink, links]
  end
end

load File.expand_path(ARGV.fetch(0))
stable = Codeweave.new(head: false)
stable.fetch
raise "stable fetch should not invoke Cargo" unless stable.events.empty?
stable.install
expected = [[:bin, :install, "codeweave"], [:bin, :symlink, { "codeweave" => "spannercg" }],
            [:pkgshare, :install, "licenses", "LICENSE"]]
raise "stable install did not stage binary, alias and notices" unless stable.events == expected
head = Codeweave.new(head: true)
head.fetch
head.install
expected = [[:command, "cargo", "fetch", "--locked"],
            [:command, "cargo", "install", "--path", "crates/cli", "--offline"]]
raise "HEAD must still run Cargo fetch and install" unless head.events == expected
puts "PASS: generated Ruby stable/HEAD hooks (controlled harness, not a Brew install)."
