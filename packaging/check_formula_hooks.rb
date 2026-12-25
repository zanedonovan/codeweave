# Executes a GENERATED formula's own Ruby branches, not a Homebrew installation.
# The pinned Homebrew Formula#fetch is an empty post-unpack dependency hook.
# No command or network request is performed by this contract harness.
require "pathname"
require "tmpdir"
require "fileutils"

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

  attr_reader :events, :buildpath

  def initialize(head:, source:, destination:)
    @head = head
    @buildpath = Pathname.new(source)
    @destination = Pathname.new(destination)
    @events = []
  end

  def build = self
  def head? = @head
  def std_cargo_fetch_args = ["--locked"]
  def std_cargo_args(path:) = ["--path", path, "--offline"]
  def system(*args) = @events << [:command, *args]
  def bin = InstallTarget.new("bin", @destination, buildpath, events)
  def pkgshare = InstallTarget.new("share/codeweave", @destination, buildpath, events)

  class InstallTarget
    def initialize(where, destination, source, events)
      @where = Pathname.new(where)
      @destination = destination
      @source = source
      @events = events
    end
    def /(relative) = InstallTarget.new((@where/relative).cleanpath, @destination, @source, @events)
    def install(*items)
      dest = @destination/@where
      FileUtils.mkdir_p(dest)
      items.each do |item|
        path = Pathname.new(item)
        path = @source/path unless path.absolute?
        FileUtils.cp_r(path, dest/path.basename)
        @events << [:install, (@where/path.basename).to_s, path.to_s]
      end
    end
    def install_symlink(links)
      links.each do |target, link|
        FileUtils.ln_s(target, @destination/@where/link)
        @events << [:symlink, (@where/link).to_s, target]
      end
    end
  end
end

load File.expand_path(ARGV.fetch(0))
root = Pathname.new(File.expand_path("..", __dir__))
manifest = "packaging/client-assets.txt"
names = (root/manifest).read.lines(chomp: true)
raise "formula must pin matching stable asset names" unless Codeweave::STABLE_CLIENT_ASSETS == names
Dir.mktmpdir do |tmp|
  source = Pathname.new(tmp)/"source"
  names.each do |name|
    FileUtils.mkdir_p((source/name).dirname)
    FileUtils.cp(root/name, source/name)
  end
  (source/"codeweave").write("synthetic binary fixture")
  FileUtils.cp(root/"LICENSE", source/"LICENSE")
  (source/"licenses").mkpath
  (source/"licenses/fixture").write("synthetic notice fixture")
  expected_assets = names.map { |name| [:install, "share/codeweave/#{name}", (source/name).to_s] }

  stable_root = Pathname.new(tmp)/"stable"
  stable = Codeweave.new(head: false, source: source, destination: stable_root)
  stable.fetch
  raise "stable fetch should not invoke Cargo" unless stable.events.empty?
  stable.install
  expected = [[:install, "bin/codeweave", (source/"codeweave").to_s], [:symlink, "bin/spannercg", "codeweave"],
              [:install, "share/codeweave/licenses", (source/"licenses").to_s],
              [:install, "share/codeweave/LICENSE", (source/"LICENSE").to_s], *expected_assets]
  raise "stable install did not stage binary, alias, notices and assets" unless stable.events == expected
  raise "wrong compatibility link" unless (stable_root/"bin/spannercg").readlink.to_s == "codeweave"

  head_root = Pathname.new(tmp)/"head"
  head = Codeweave.new(head: true, source: source, destination: head_root)
  head.fetch
  head.install
  expected = [[:command, "cargo", "fetch", "--locked"],
              [:command, "cargo", "install", "--path", "crates/cli", "--offline"], *expected_assets]
  raise "HEAD must still run Cargo fetch/install and stage assets" unless head.events == expected
  [stable_root, head_root].each do |destination|
    names.each { |name| raise "asset bytes changed: #{name}" unless (destination/"share/codeweave"/name).binread == (root/name).binread }
    actual = Dir.glob("**/*", File::FNM_DOTMATCH, base: (destination/"share/codeweave").to_s).select do |name|
      (destination/"share/codeweave"/name).file?
    end.sort
    expected_files = destination == stable_root ? (names + ["LICENSE", "licenses/fixture"]).sort : names
    raise "unexpected installed file" unless actual == expected_files
  end

  original = (source/manifest).read
  [
    [names - ["plugin/README.md"], /Stable client asset manifest differs/],
    [(names + ["plugin/.mcp.json"]).sort, /Invalid client asset manifest/],
    [(names + ["plugin/../private"]).sort, /Invalid client asset manifest/],
    [(names + ["plugin/readme.MD"]).sort, /casefold collision/],
    [(names + ["plugin/PI/local.json"]).sort, /casefold collision/],
  ].each do |invalid, message|
    (source/manifest).write(invalid.join("\n") + "\n")
    rejected = Codeweave.new(head: false, source: source, destination: stable_root)
    begin
      rejected.install
      raise "malformed or mismatched manifest accepted"
    rescue RuntimeError => e
      raise unless e.message.match?(message)
    end
    raise "invalid stable manifest performed work" unless rejected.events.empty?
  end
  (source/manifest).write(original)
  file = source/"plugin/.mcp.json"
  file.unlink
  file.make_symlink(root/"plugin/.mcp.json")
  rejected = Codeweave.new(head: false, source: source, destination: stable_root)
  begin
    rejected.install
    raise "symlink asset accepted"
  rescue RuntimeError => e
    raise unless e.message.match?(/Unsafe client asset/)
  end
  raise "unsafe stable symlink performed work" unless rejected.events.empty?
  file.unlink
  FileUtils.cp(root/"plugin/.mcp.json", file)
  File.link(file, Pathname.new(tmp)/"outside-hardlink")
  rejected = Codeweave.new(head: false, source: source, destination: stable_root)
  begin
    rejected.install
    raise "hardlinked asset accepted"
  rescue RuntimeError => e
    raise unless e.message.match?(/Unsafe multiply-linked client asset/)
  end
  raise "unsafe stable hardlink performed work" unless rejected.events.empty?
end
puts "PASS: generated stable/HEAD formula hooks, exact inert assets and refusal controls (Ruby harness, not a Brew install)."
