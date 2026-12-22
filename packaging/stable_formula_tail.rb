  head do
    url "https://github.com/zanedonovan/codeweave.git", branch: "main"
    depends_on "cmake" => :build
    depends_on "rust" => :build
  end

  deny_network_access!

  # Homebrew downloads/stages active_spec first. This hook only fetches HEAD Cargo dependencies.
  def fetch
    system "cargo", "fetch", *std_cargo_fetch_args if build.head?
  end

  def install
    if build.head?
      system "cargo", "install", *std_cargo_args(path: "crates/cli")
    else
      bin.install "codeweave"
      bin.install_symlink "codeweave" => "spannercg"
      pkgshare.install "licenses", "LICENSE"
    end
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
