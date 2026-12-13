//! 批量上传队列（纯状态机，不含网络与 UI）。
//!
//! 历史页多选后把条目交给队列，app 层逐项发起上传、把结果回写到队列。
//! 失败项保留在队列里，可以单独重试；对应的本地历史条目永远不删。

/// 单个队列项的状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ItemState {
    /// 等待上传。
    Queued,
    /// 已交给后台线程。
    Uploading,
    /// 上传成功，携带公开 URL。
    Done(String),
    /// 上传失败，携带可读原因。
    Failed(String),
    /// 没有上传条件（例如条目不是图片）。
    Skipped(String),
}

impl ItemState {
    pub fn is_pending(&self) -> bool {
        matches!(self, Self::Queued | Self::Uploading)
    }

    pub fn is_failed(&self) -> bool {
        matches!(self, Self::Failed(_))
    }

    pub fn url(&self) -> Option<&str> {
        match self {
            Self::Done(url) => Some(url),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct QueueItem {
    /// 历史条目 id（上传成功后回写链接用它）。
    pub id: String,
    /// 列表里显示的名称（一般是时间或文件名）。
    pub label: String,
    pub state: ItemState,
}

impl QueueItem {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            state: ItemState::Queued,
        }
    }

    pub fn skipped(
        id: impl Into<String>,
        label: impl Into<String>,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            state: ItemState::Skipped(reason.into()),
        }
    }
}

/// 批量上传队列。
#[derive(Clone, Debug, Default)]
pub struct UploadQueue {
    items: Vec<QueueItem>,
}

impl UploadQueue {
    pub fn new(items: Vec<QueueItem>) -> Self {
        Self { items }
    }

    pub fn items(&self) -> &[QueueItem] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// 下一个待上传项。`Uploading` 视为已被占用，不重复取。
    pub fn next_queued(&self) -> Option<usize> {
        self.items.iter().position(|i| i.state == ItemState::Queued)
    }

    pub fn mark_uploading(&mut self, index: usize) -> bool {
        let Some(item) = self.items.get_mut(index) else {
            return false;
        };
        if item.state != ItemState::Queued {
            return false;
        }
        item.state = ItemState::Uploading;
        true
    }

    pub fn succeed(&mut self, index: usize, url: impl Into<String>) -> bool {
        let Some(item) = self.items.get_mut(index) else {
            return false;
        };
        if !matches!(item.state, ItemState::Uploading | ItemState::Queued) {
            return false;
        }
        item.state = ItemState::Done(url.into());
        true
    }

    pub fn fail(&mut self, index: usize, error: impl Into<String>) -> bool {
        let Some(item) = self.items.get_mut(index) else {
            return false;
        };
        if !matches!(item.state, ItemState::Uploading | ItemState::Queued) {
            return false;
        }
        item.state = ItemState::Failed(error.into());
        true
    }

    /// 失败项重新排队。只有 `Failed` 可以重试；`Skipped` 与已成功项返回 false。
    pub fn retry(&mut self, index: usize) -> bool {
        let Some(item) = self.items.get_mut(index) else {
            return false;
        };
        if !item.state.is_failed() {
            return false;
        }
        item.state = ItemState::Queued;
        true
    }

    /// (成功数, 失败数, 跳过数, 总数)。
    pub fn counts(&self) -> (usize, usize, usize, usize) {
        let mut done = 0;
        let mut failed = 0;
        let mut skipped = 0;
        for item in &self.items {
            match item.state {
                ItemState::Done(_) => done += 1,
                ItemState::Failed(_) => failed += 1,
                ItemState::Skipped(_) => skipped += 1,
                _ => {}
            }
        }
        (done, failed, skipped, self.items.len())
    }

    /// 没有排队/上传中的项了（成功、失败、跳过都算结束）。
    pub fn finished(&self) -> bool {
        !self.items.iter().any(|i| i.state.is_pending())
    }

    /// 已成功的链接，按队列顺序。
    pub fn urls(&self) -> Vec<String> {
        self.items
            .iter()
            .filter_map(|i| i.state.url().map(str::to_owned))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queue() -> UploadQueue {
        UploadQueue::new(vec![
            QueueItem::new("a", "10:00"),
            QueueItem::new("b", "10:01"),
            QueueItem::skipped("c", "note.txt", "not an image"),
        ])
    }

    #[test]
    fn succeeds_in_order_and_stops_when_finished() {
        let mut q = queue();
        assert_eq!(q.next_queued(), Some(0));
        assert!(q.mark_uploading(0));
        assert_eq!(q.next_queued(), Some(1), "uploading item must not repeat");
        assert!(q.succeed(0, "https://a"));
        assert_eq!(q.counts(), (1, 0, 1, 3));
        assert!(!q.finished());
        assert!(q.mark_uploading(1));
        assert!(!q.mark_uploading(1), "already uploading");
        assert!(q.fail(1, "timeout"));
        assert!(q.finished());
        assert_eq!(q.counts(), (1, 1, 1, 3));
        assert_eq!(q.urls(), vec!["https://a".to_string()]);
    }

    #[test]
    fn failed_item_can_be_retried_one_by_one() {
        let mut q = UploadQueue::new(vec![
            QueueItem::new("a", "10:00"),
            QueueItem::skipped("b", "note.txt", "not an image"),
        ]);
        assert!(q.mark_uploading(0));
        assert!(q.fail(0, "503"));
        assert!(q.finished());
        assert!(q.retry(0));
        assert!(!q.finished());
        assert_eq!(q.next_queued(), Some(0));
        assert!(q.mark_uploading(0));
        assert!(q.succeed(0, "https://retry"));
        assert_eq!(q.counts(), (1, 0, 1, 2));
    }

    #[test]
    fn retry_rejects_done_skipped_and_out_of_range() {
        let mut q = queue();
        assert!(!q.retry(2), "skipped is terminal");
        assert!(!q.retry(99));
        assert!(q.mark_uploading(0));
        assert!(q.succeed(0, "https://a"));
        assert!(!q.retry(0), "done is terminal");
    }

    #[test]
    fn failed_count_and_urls_follow_completion() {
        let mut q = UploadQueue::new(vec![
            QueueItem::new("a", "a"),
            QueueItem::new("b", "b"),
            QueueItem::new("c", "c"),
        ]);
        for i in 0..3 {
            assert!(q.mark_uploading(i));
        }
        assert!(q.succeed(0, "u1"));
        assert!(q.fail(1, "bad"));
        assert!(q.succeed(2, "u3"));
        assert!(q.finished());
        assert_eq!(q.counts(), (2, 1, 0, 3));
        assert_eq!(q.urls(), vec!["u1".to_string(), "u3".to_string()]);
    }
}
