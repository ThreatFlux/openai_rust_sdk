//! Shapes shared by several administration resources

use crate::api::common::ListQueryParams;
use crate::models::wire::reply;
use crate::{De, Ser};
use serde_json::Value;

/// Query parameters of administration list endpoints.
///
/// Not every endpoint supports every parameter; see the endpoint's reference.
#[derive(Debug, Clone, Default, PartialEq, Eq, Ser, De)]
pub struct ListAdminParams {
    /// Maximum number of items to return.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Cursor for pagination: return items after this ID, or the `next` value
    /// of the previous page where the list has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    /// Cursor for pagination: return items before this ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// Sort order, `asc` or `desc`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<String>,
    /// Filters of the specific endpoint, such as `("include_archived", "true")`
    /// for projects or `("emails", "a@example.com")` for users. Repeat a name
    /// to pass several values.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub filters: Vec<(String, String)>,
}

impl ListAdminParams {
    /// Start with no parameters
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the page size
    #[must_use]
    pub const fn with_limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Set the cursor to continue after
    #[must_use]
    pub fn with_after(mut self, after: impl Into<String>) -> Self {
        self.after = Some(after.into());
        self
    }

    /// Set the cursor to end before
    #[must_use]
    pub fn with_before(mut self, before: impl Into<String>) -> Self {
        self.before = Some(before.into());
        self
    }

    /// Set the sort order, `asc` or `desc`
    #[must_use]
    pub fn with_order(mut self, order: impl Into<String>) -> Self {
        self.order = Some(order.into());
        self
    }

    /// Add a filter of the specific endpoint
    #[must_use]
    #[allow(clippy::needless_pass_by_value)]
    pub fn with_filter(mut self, name: impl Into<String>, value: impl ToString) -> Self {
        self.filters.push((name.into(), value.to_string()));
        self
    }
}

impl ListQueryParams for ListAdminParams {
    fn limit(&self) -> Option<u32> {
        self.limit
    }

    fn order_str(&self) -> Option<&str> {
        self.order.as_deref()
    }

    fn after(&self) -> Option<&String> {
        self.after.as_ref()
    }

    fn before(&self) -> Option<&String> {
        self.before.as_ref()
    }
}

/// One page of administration resources
#[derive(Debug, Clone, PartialEq, Ser, De)]
pub struct AdminList<T> {
    /// The object type, `list` or `page`
    pub object: String,
    /// The resources of this page
    pub data: Vec<T>,
    /// Whether another page follows
    #[serde(default)]
    pub has_more: bool,
    /// Cursor of the next page, for lists that page by cursor instead of ID
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    /// ID of the first resource of this page
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_id: Option<String>,
    /// ID of the last resource of this page
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_id: Option<String>,
}

impl<T> AdminList<T> {
    /// The value to pass to [`ListAdminParams::with_after`] for the next page. `None` although
    /// `has_more` is set means that the list broke off.
    ///
    /// Health alert rules take it as a `page` filter instead.
    #[must_use]
    pub fn next_cursor(&self) -> Option<&str> {
        if self.has_more {
            self.next.as_deref().or(self.last_id.as_deref())
        } else {
            None
        }
    }
}

/// A paginated administration resource. The API may add fields to individual
/// resources over time, so the resource payload remains extensible JSON.
pub type AdminResourceList = AdminList<Value>;

/// Default of [`AdminDeleted::deleted`], for replies that leave the field out
const fn deleted() -> bool {
    true
}

reply! {
    /// Acknowledges that a resource was deleted or a membership removed
    AdminDeleted {
        /// The object type, ending in `.deleted`
        object: String,
        /// ID of the deleted resource, where it has one
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// Whether the resource was deleted. True where the reply leaves it out.
        #[serde(default = "deleted")]
        deleted: bool,
    }
}
