//! 服务层（跨领域 I/O 封装，如账户 HTTP 客户端）：命令薄层转发到此。
//!
//! 约定：本层不接触 `rusqlite::Connection`（避免连接守卫跨 await），DB 读写由命令层负责。

pub mod account;
