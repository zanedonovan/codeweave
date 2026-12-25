# Controlled Ruby harness: exercises the actual HEAD formula method with files,
# not Homebrew's installer. Never runs Cargo, client applications, or services.
require "pathname"
require "tmpdir"
require "fileutils"

class Formula
  class << self
    def desc(*) = nil
    def homepage(*) = nil
    def license(*) = nil
    def head(*) = nil
    def depends_on(*) = nil
    def deny_network_access! = nil
    def test(*) = nil
  end
  attr_reader :events, :buildpath
  def initialize(source, destination)
    @buildpath = Pathname.new(source)
    @destination = Pathname.new(destination)
    @events = []
  end
  def pkgshare = InstallTarget.new(@destination, @events)
  def std_cargo_args(path:) = ["--path", path, "--offline"]
  def system(*args) = @events << [:command, *args]
  class InstallTarget
    def initialize(path, events)
      @path = path
      @events = events
    end
    def /(relative) = InstallTarget.new(@path/relative, @events)
    def install(source)
      FileUtils.mkdir_p(@path)
      FileUtils.cp(source, @path/source.basename)
      @events << [:asset, source.to_s]
    end
  end
end

load File.expand_path(ARGV.fetch(0))
root = Pathname.new(File.expand_path("..", __dir__))
manifest = "packaging/client-assets.txt"
names = (root/manifest).read.lines(chomp: true)
Dir.mktmpdir do |tmp|
  source = Pathname.new(tmp)/"source"
  target = Pathname.new(tmp)/"pkgshare"
  names.each do |name|
    FileUtils.mkdir_p((source/name).dirname)
    FileUtils.cp(root/name, source/name)
  end
  formula = Codeweave.new(source, target)
  formula.install
  raise "unexpected command or asset count" unless formula.events == [[:command, "cargo", "install", "--path", "crates/cli", "--offline"], *names.map { |name| [:asset, (source/name).to_s] }]
  names.each { |name| raise "asset mismatch #{name}" unless (target/name).binread == (root/name).binread }
  actual = Dir.glob("**/*", File::FNM_DOTMATCH, base: target.to_s).select { |name| (target/name).file? }.sort
  raise "unexpected installed file" unless actual == names
  original = (source/manifest).read
  ["plugin/../private", "plugin//private", "plugin/.mcp.json", "/absolute", "plugin/readme.MD", "plugin/PI/new.json"].each do |bad|
    (source/manifest).write((names+[bad]).sort.join("\n")+"\n")
    rejected = Codeweave.new(source, target)
    begin
      rejected.install
      raise "malformed manifest accepted"
    rescue RuntimeError => e
      raise unless e.message.match?(/Invalid client asset manifest/)
    end
    raise "malformed manifest performed work" unless rejected.events.empty?
  end
  (source/manifest).write(original)
  link = source/"plugin/.mcp.json"
  link.unlink
  link.make_symlink(root/"plugin/.mcp.json")
  rejected = Codeweave.new(source, target)
  begin
    rejected.install
    raise "symlink asset accepted"
  rescue RuntimeError => e
    raise unless e.message.match?(/Unsafe client asset/)
  end
  raise "unsafe asset performed work" unless rejected.events.empty?
  link.unlink
  FileUtils.cp(root/"plugin/.mcp.json", link)
  File.link(link, Pathname.new(tmp)/"linked-outside")
  rejected = Codeweave.new(source, target)
  begin
    rejected.install
    raise "hardlinked asset accepted"
  rescue RuntimeError => e
    raise unless e.message.match?(/Unsafe multiply-linked client asset/)
  end
  raise "unsafe hardlinked asset performed work" unless rejected.events.empty?
end
puts "PASS: actual HEAD formula asset-copy method and refusal controls (Ruby harness, not Brew)"
