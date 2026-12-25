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

  # Build inputs are the staged source, not paths in the user's home.
  def client_asset_file(relative)
    current = buildpath
    parts = relative.split("/", -1)
    parts.each_with_index do |part, i|
      current /= part
      raise "Unsafe client asset: #{relative}" if current.symlink?
      regular = i == parts.length - 1 ? current.file? : current.directory?
      raise "Missing or nonregular client asset: #{relative}" unless regular
    end
    raise "Unsafe multiply-linked client asset: #{relative}" unless current.stat.nlink == 1
    raise "Client asset exceeds budget: #{relative}" if current.size > 1_048_576
    current
  end

  def client_assets
    manifest = "packaging/client-assets.txt"
    path = client_asset_file(manifest)
    raise "Client asset manifest exceeds budget" if path.size > 16_384
    content = path.read
    raise "Invalid client asset manifest" unless content.end_with?("\n") && !content.include?("\r")
    names = content.lines(chomp: true)
    fixed = [".agents/plugins/marketplace.json", "docs/clients.md", "docs/service/codeweave.service.example",
             "docs/service/local.codeweave.plist.example", manifest]
    unless names.length.between?(1, 128) && names == names.sort.uniq && (fixed - names).empty? &&
           names.all? { |name| name.match?(%r{\A[A-Za-z0-9._/-]+\z}) &&
                                !name.split("/", -1).any? { |part| ["", ".", ".."].include?(part) } &&
                                (fixed.include?(name) || name.start_with?("plugin/")) }
      raise "Invalid client asset manifest"
    end
    # Homebrew also runs on case-insensitive filesystems. Reject collisions
    # in both leaf names and their ancestor spellings before opening assets.
    seen = {}
    names.each do |name|
      parts = name.split("/")
      parts.length.times do |i|
        prefix = parts.take(i + 1).join("/")
        key = prefix.downcase
        raise "Invalid client asset manifest: casefold collision" if seen.key?(key) && seen[key] != prefix
        seen[key] = prefix
      end
    end
    unless build.head? || names == STABLE_CLIENT_ASSETS
      raise "Stable client asset manifest differs from verified release"
    end
    names.map { |name| [Pathname.new(name), client_asset_file(name)] }
  end

  def install
    assets = client_assets
    if build.head?
      system "cargo", "install", *std_cargo_args(path: "crates/cli")
    else
      bin.install "codeweave"
      bin.install_symlink "codeweave" => "spannercg"
      pkgshare.install "licenses", "LICENSE"
    end
    assets.each { |relative, source| (pkgshare/relative.dirname).install source }
  end

  test do
    (testpath/"code").mkpath
    (testpath/"code/sample.py").write "def brew_formula_smoke():\n    return 17\n"
    db = testpath/"graph.db"
    system bin/"codeweave", "--db", db, "--repo", "sample", "index", testpath/"code"
    answer = shell_output("#{bin}/codeweave --db #{db} --repo sample query brew_formula_smoke")
    assert_match "brew_formula_smoke", answer
    assert_predicate bin/"spannercg", :executable?
    assert_predicate pkgshare/".agents/plugins/marketplace.json", :file?
    assert_predicate pkgshare/"plugin/.mcp.json", :file?
    assert_predicate pkgshare/"plugin/pi/index.js", :file?
    assert_predicate pkgshare/"docs/service/codeweave.service.example", :file?
    assert_predicate pkgshare/"docs/service/local.codeweave.plist.example", :file?
  end
end
