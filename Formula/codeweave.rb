class Codeweave < Formula
  desc "Local and self-hosted code graph for coding agents"
  homepage "https://github.com/zanedonovan/codeweave"
  license "MIT"
  head "https://github.com/zanedonovan/codeweave.git", branch: "main"

  depends_on "cmake" => :build
  depends_on "rust" => :build

  deny_network_access!

  def fetch
    system "cargo", "fetch", *std_cargo_fetch_args
  end

  def install
    system "cargo", "install", *std_cargo_args(path: "crates/cli")
  end

  test do
    (testpath/"code").mkpath
    (testpath/"code/sample.py").write "def brew_formula_smoke():\n    return 17\n"
    db = testpath/"graph.db"
    system bin/"codeweave", "--db", db, "--repo", "sample", "index", testpath/"code"
    answer = shell_output("#{bin}/codeweave --db #{db} --repo sample query brew_formula_smoke")
    assert_match "brew_formula_smoke", answer
    assert_predicate bin/"spannercg", :executable?
  end
end
