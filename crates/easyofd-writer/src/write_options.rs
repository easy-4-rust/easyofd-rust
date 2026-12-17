//! 写入选项。

use easyofd_core::OfdMetadata;
use time::{PlainDateTime, UtcDateTime};

/// OFD 写入选项。
#[derive(Debug, Clone)]
pub struct WriteOptions {
    /// 文档元数据。
    pub metadata: OfdMetadata,
}

impl Default for WriteOptions {
    fn default() -> Self {
        let now = UtcDateTime::now();
        Self {
            metadata: OfdMetadata {
                creation_date: Some(PlainDateTime::new(now.date(), now.time())),
                ..OfdMetadata::default()
            },
        }
    }
}
