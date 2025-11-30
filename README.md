# Atuin Heatmap

`atuin-heatmap` 是一个命令行工具，可从 Atuin 的 SQLite 历史数据库生成 GitHub 风格的命令使用热力图。工具会聚合最近 365 天的使用次数，输出带有透明背景的 PNG 图片，方便在报告或文档中引用。

## 安装

确保已安装 Rust 工具链（建议使用 `rustup`）。然后在仓库根目录运行：

```bash
cargo build --release
```

生成的二进制位于 `target/release/atuin-heatmap`。

## 使用方式

```bash
target/release/atuin-heatmap [OPTIONS]
```

常用选项：

- `-d, --db <PATH>`：Atuin SQLite 数据库路径，默认 `~/.local/share/atuin/history.db`
- `-t, --table <NAME>`：历史记录所在表名，默认 `history`
- `-c, --time-col <NAME>`：时间戳列名，默认 `timestamp`
- `-o, --out <PATH>`：热力图输出 PNG 路径，默认 `heatmap.png`

热力图仅包含最近 365 天的数据，上界为当前日期。所有查询在 SQLite 内完成，性能更稳定。

## 示例

生成默认热力图：

```bash
target/release/atuin-heatmap
```

指定数据库位置与输出文件：

```bash
target/release/atuin-heatmap \
  --db ~/.config/atuin/history.db \
  --out ~/Desktop/atuin-heatmap.png
```

完成后 CLI 会输出保存路径，可直接打开 PNG 查看结果。
