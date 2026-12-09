// Progressive enhancement: fill in the latest version, size and SHA-256 from
// the GitHub Releases API. The page works without it (links use the stable
// /releases/latest/download/ URL).
(async () => {
  const REPO = "4nglp/hoshii-rs";
  const ASSET = "Hoshii_x64-setup.exe";
  try {
    const res = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (!res.ok) return;
    const release = await res.json();
    const asset = (release.assets || []).find((a) => a.name === ASSET);

    if (release.tag_name) document.getElementById("version").textContent = release.tag_name;
    if (!asset) return;

    const mb = (asset.size / (1024 * 1024)).toFixed(1);
    document.getElementById("size").textContent = ` · ${mb} MB`;

    // GitHub reports a digest for each release asset ("sha256:<hex>").
    let sha = asset.digest && asset.digest.startsWith("sha256:") ? asset.digest.slice(7) : null;
    // Fallback: the workflow also writes the hash into the release notes.
    if (!sha && release.body) {
      const m = release.body.match(/\b[a-f0-9]{64}\b/i);
      if (m) sha = m[0];
    }
    if (sha) document.getElementById("sha256").textContent = sha.toUpperCase();
  } catch {
    /* offline or rate-limited: keep the static values */
  }
})();
