# 获取固定的官方参考

源码仓库不提交官方参考副本或二进制资产。新工作目录需要 Python 3.10+、Git、`curl.exe` 以及 `Cargo.toml` 指定的 Rust 工具链。

以下命令用于首次创建参考目录；提交号来自已提交的锁定文件，而不是运行命令时的最新分支：

```powershell
$lock = Get-Content -LiteralPath docs/upstream-lock.json -Raw | ConvertFrom-Json
New-Item -ItemType Directory -Path reference/Mindustry, reference/Arc -Force | Out-Null

git -C reference/Mindustry init
git -C reference/Mindustry remote add origin $lock.repository
git -C reference/Mindustry fetch --depth 1 origin $lock.commit
git -C reference/Mindustry checkout --detach FETCH_HEAD

git -C reference/Arc init
git -C reference/Arc remote add origin $lock.dependencies.arc.repository
git -C reference/Arc fetch --depth 1 origin $lock.dependencies.arc.commit
git -C reference/Arc checkout --detach FETCH_HEAD

curl.exe -f -sS -L $lock.tree_api_url -o reference/mindustry-tree.json
curl.exe -f -sS -L "https://api.github.com/repos/Anuken/Mindustry/commits/$($lock.commit)" -o reference/mindustry-head.json
curl.exe -f -sS -L $lock.dependencies.arc.tree_api_url -o reference/arc-tree.json

python tools/port_inventory.py
python tools/port_inventory.py --stage-assets target/assets
```

清单生成会核对官方树、固定提交和每个本地文件的内容；只更新 `docs/port-manifest.json`、`docs/arc-manifest.json` 和 `docs/PORT_STATUS.md`。资产暂存只复制清单中的已校验官方资源，布局见 `ASSETS.md`。

按需获取单个 Arc 源文件可使用 `--fetch-arc`，它复用本机已配置的 GitHub Git 凭据。构建检查由集成代理统一执行；本工具不运行测试。

Windows 的系统代理配置不会自动应用到 Git / `curl.exe`。需要代理时，对 Git 命令使用 `git -c http.proxy=<代理URL> ...`，对 curl 使用 `--proxy <代理URL>`，对源码补取命令同样使用 `--proxy <代理URL>`；这些选项不改全局配置。
