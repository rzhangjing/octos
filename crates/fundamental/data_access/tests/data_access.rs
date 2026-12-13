//! data_access 公共 API 的集成测试。
//!
//! 测试按行为分组：
//! * 单对象 guard 与版本；

use data_access::{
    ContainerKind, DataError, DataManager, Key8, KeyFilter, ObjectRef, TypeHandle, TypeSchema,
};

fn key(fields: [i64; 8]) -> Key8 {
    Key8::new(fields)
}

fn schema(name: &str, kind: ContainerKind) -> TypeSchema {
    TypeSchema::numbered(name, kind)
}

fn track_key(scenario: i64, time: i64) -> Key8 {
    key([scenario, 2, 3, 4, 5, time, 7, 8])
}

// 测试目标：验证 `object_guard_reads_the_whole_container` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
// * 批量读取、批量写入；
// * 快照与引用失效；
// * 过滤器、清除和边界错误；
// * 多类型清除与预校验。
//

#[test]
fn object_guard_reads_the_whole_container() {
    let manager = DataManager::new();
    let tracks = manager.register::<Vec<i64>>(schema("tracks", ContainerKind::List));
    let k = key([1, 0, 0, 0, 0, 0, 0, 0]);
    tracks.insert(k, vec![1, 2, 3]).unwrap();

    let guard = tracks.read(k).unwrap();
    assert_eq!(&*guard, &vec![1, 2, 3]);
    assert_eq!(guard.len(), 3);
}

// 测试目标：验证 `write_guard_bumps_object_version_on_mutation` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
#[test]
fn write_guard_bumps_object_version_on_mutation() {
    let manager = DataManager::new();
    let tracks = manager.register::<Vec<i64>>(schema("tracks", ContainerKind::List));
    let k = key([1, 0, 0, 0, 0, 0, 0, 0]);
    tracks.insert(k, vec![1]).unwrap();
    let before = tracks.object_meta(k).unwrap().version;

    {
        let mut guard = tracks.write(k).unwrap();
        guard.push(2);
    }

    let after = tracks.object_meta(k).unwrap().version;
    assert_eq!(after, before + 1);
    assert_eq!(tracks.read_cloned(k).unwrap(), vec![1, 2]);
}

// 测试目标：验证 `read_many_reports_found_and_missing` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
#[test]
fn read_many_reports_found_and_missing() {
    let manager = DataManager::new();
    let tracks = manager.register::<i64>(schema("scalar", ContainerKind::Scalar));
    let a = key([1, 0, 0, 0, 0, 0, 0, 0]);
    let b = key([2, 0, 0, 0, 0, 0, 0, 0]);
    let missing = key([3, 0, 0, 0, 0, 0, 0, 0]);
    tracks.insert(a, 10).unwrap();
    tracks.insert(b, 20).unwrap();

    let (found, missing_keys) =
        tracks.read_many(&[a, missing], |batch| (batch.found.len(), batch.missing));
    assert_eq!(found, 1);
    assert_eq!(missing_keys, vec![missing]);
}

// 测试目标：验证 `bulk_insert_is_all_or_nothing` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
#[test]
fn bulk_insert_is_all_or_nothing() {
    let manager = DataManager::new();
    let tracks = manager.register::<i64>(schema("scalar", ContainerKind::Scalar));
    let a = key([1, 0, 0, 0, 0, 0, 0, 0]);
    let b = key([2, 0, 0, 0, 0, 0, 0, 0]);
    tracks.insert(b, 2).unwrap();

    let result = tracks.bulk_insert(vec![(a, 1), (b, 2)]);
    assert_eq!(result, Err(DataError::DuplicateKey));
    assert!(!tracks.contains(a));
    assert_eq!(tracks.len(), 1);
}

// 测试目标：验证 `bulk_replace_replaces_the_type_and_stales_old_refs` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
#[test]
fn bulk_replace_replaces_the_type_and_stales_old_refs() {
    let manager = DataManager::new();
    let tracks = manager.register::<i64>(schema("scalar", ContainerKind::Scalar));
    let old = key([1, 0, 0, 0, 0, 0, 0, 0]);
    let new = key([2, 0, 0, 0, 0, 0, 0, 0]);
    let old_ref = tracks.insert_ref(old, 1).unwrap();

    tracks.bulk_replace(vec![(new, 2)]).unwrap();

    assert!(!tracks.contains(old));
    assert_eq!(
        tracks.read_ref(&old_ref).err(),
        Some(DataError::StaleObject)
    );
    assert_eq!(tracks.read_cloned(new).unwrap(), 2);
}

// 测试目标：验证 `clear_contents_keeps_the_object` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
#[test]
fn clear_contents_keeps_the_object() {
    let manager = DataManager::new();
    let tracks = manager.register::<Vec<i64>>(schema("tracks", ContainerKind::List));
    let k = key([1, 0, 0, 0, 0, 0, 0, 0]);
    tracks.insert(k, vec![1, 2]).unwrap();

    tracks.clear_contents(k).unwrap();

    assert!(tracks.contains(k));
    assert!(tracks.read_cloned(k).unwrap().is_empty());
}

// 测试目标：验证 `clear_where_removes_matching_objects_only` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
// 所有测试都通过公开接口操作，不直接访问内部 SlotMap 或索引结构；
// 这样测试失败通常意味着可观察行为发生回归，而不是内部重构。
//
// 测试中的 Key 使用最小可辨识字段，避免依赖字段顺序之外的知识。
//
#[test]

fn clear_where_removes_matching_objects_only() {
    let manager = DataManager::new();
    let tracks = manager.register::<i64>(schema("track", ContainerKind::Array));
    let first = track_key(1, 10);
    let second = track_key(1, 20);
    let third = track_key(2, 30);
    tracks.insert(first, 1).unwrap();
    tracks.insert(second, 2).unwrap();
    tracks.insert(third, 3).unwrap();

    let removed = tracks.clear_by_field(0, 1).unwrap();
    assert_eq!(removed, 2);
    assert!(!tracks.contains(first));
    assert!(!tracks.contains(second));
    assert!(tracks.contains(third));
}

// 测试目标：验证 `clear_where_supports_multiple_fields` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
#[test]
fn clear_where_supports_multiple_fields() {
    let manager = DataManager::new();
    let events = manager.register::<i64>(schema("events", ContainerKind::Array));
    let a = key([1, 2, 0, 0, 0, 0, 0, 0]);
    let b = key([1, 2, 9, 0, 0, 0, 0, 0]);
    let c = key([1, 3, 0, 0, 0, 0, 0, 0]);
    events.insert(a, 1).unwrap();
    events.insert(b, 2).unwrap();
    events.insert(c, 3).unwrap();

    let filter = KeyFilter::new().eq(0, 1).eq(1, 2).eq(2, 9);
    assert_eq!(events.clear_where(&filter).unwrap(), 1);
    assert!(events.contains(a));
    assert!(!events.contains(b));
    assert!(events.contains(c));
}

// 测试目标：验证 `unrestricted_clear_is_rejected` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
#[test]
fn unrestricted_clear_is_rejected() {
    let manager = DataManager::new();
    let tracks = manager.register::<i64>(schema("scalar", ContainerKind::Scalar));
    let filter = KeyFilter::new();
    assert_eq!(
        tracks.clear_where(&filter),
        Err(DataError::UnrestrictedClear)
    );
}

// 测试目标：验证 `conflicting_filter_is_rejected` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
#[test]
fn conflicting_filter_is_rejected() {
    let manager = DataManager::new();
    let tracks = manager.register::<i64>(schema("scalar", ContainerKind::Scalar));
    let filter = KeyFilter::new().eq(0, 1).eq(0, 2);
    assert_eq!(
        tracks.clear_where(&filter),
        Err(DataError::ConflictingFilter)
    );
}

// 测试目标：验证 `snapshot_is_isolated_from_later_mutation` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
#[test]
fn snapshot_is_isolated_from_later_mutation() {
    let manager = DataManager::new();
    let tracks = manager.register::<i64>(schema("scalar", ContainerKind::Scalar));
    let k = key([1, 0, 0, 0, 0, 0, 0, 0]);
    tracks.insert(k, 10).unwrap();

    let snapshot = tracks.snapshot_keys(&[k]).unwrap();
    tracks.replace(k, 20).unwrap();

    assert_eq!(snapshot.get(&k), Some(&10));
    assert_eq!(tracks.read_cloned(k).unwrap(), 20);
}

// 测试目标：验证 `stale_object_ref_is_detected_after_remove` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
#[test]
fn stale_object_ref_is_detected_after_remove() {
    let manager = DataManager::new();
    let tracks = manager.register::<i64>(schema("scalar", ContainerKind::Scalar));
    let k = key([1, 0, 0, 0, 0, 0, 0, 0]);
    let object: ObjectRef = tracks.insert_ref(k, 10).unwrap();

    assert!(tracks.remove(k).unwrap());
    assert_eq!(tracks.read_ref(&object).err(), Some(DataError::StaleObject));
}

// 测试目标：验证 `update_if_rejects_a_stale_version` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
#[test]
fn update_if_rejects_a_stale_version() {
    let manager = DataManager::new();
    let tracks = manager.register::<i64>(schema("scalar", ContainerKind::Scalar));
    let k = key([1, 0, 0, 0, 0, 0, 0, 0]);
    tracks.insert(k, 10).unwrap();
    let version = tracks.object_meta(k).unwrap().version;

    tracks.update(k, |value| *value = 20).unwrap();
    assert_eq!(
        tracks.update_if(k, version, |value| *value = 30),
        Err(DataError::VersionConflict)
    );
    assert_eq!(tracks.read_cloned(k).unwrap(), 20);
}

// 测试目标：验证 `query_keys_uses_key_order_and_limit` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
#[test]
fn query_keys_uses_key_order_and_limit() {
    let manager = DataManager::new();
    let tracks = manager.register::<i64>(schema("track", ContainerKind::Array));
    tracks.insert(track_key(1, 30), 3).unwrap();
    tracks.insert(track_key(1, 10), 1).unwrap();
    tracks.insert(track_key(1, 20), 2).unwrap();
    tracks.insert(track_key(2, 10), 4).unwrap();

    let filter = KeyFilter::new().eq(0, 1);
    let keys = tracks.query_keys(&filter, 2).unwrap();
    assert_eq!(keys, vec![track_key(1, 10), track_key(1, 20)]);
}

// 测试目标：验证 `for_each_can_stop_early` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
#[test]
fn for_each_can_stop_early() {
    let manager = DataManager::new();
    let tracks = manager.register::<i64>(schema("scalar", ContainerKind::Scalar));
    for index in 0..10 {
        tracks
            .insert(key([index, 0, 0, 0, 0, 0, 0, 0]), index)
            .unwrap();
    }

    let mut visited = 0;
    tracks.for_each(|_, _| {
        visited += 1;
        if visited == 3 {
            std::ops::ControlFlow::Break(())
        } else {
            std::ops::ControlFlow::Continue(())
        }
    });
    assert_eq!(visited, 3);
}

// 测试目标：验证 `manager_clears_multiple_types_with_individual_filters` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
// 测试不追求覆盖所有内部实现，而是锁定外部契约：返回错误、删除数量、
// 快照隔离和版本语义。这样后续重构索引或锁实现时，测试仍然有约束力。
// 新增公开接口时，应优先补一个行为测试，再补实现。
#[test]

fn manager_clears_multiple_types_with_individual_filters() {
    let manager = DataManager::new();
    let tracks = manager.register::<i64>(schema("track", ContainerKind::Array));
    let events = manager.register::<i64>(schema("events", ContainerKind::Array));

    let track = key([1, 0, 0, 0, 0, 0, 0, 0]);
    let event = key([1, 9, 0, 0, 0, 0, 0, 0]);
    tracks.insert(track, 1).unwrap();
    events.insert(event, 2).unwrap();

    let report = manager
        .clear_where_many(&[
            (tracks.id(), KeyFilter::new().eq(0, 1)),
            (events.id(), KeyFilter::new().eq(0, 1).eq(1, 9)),
        ])
        .unwrap();

    assert_eq!(report.total, 2);
    assert_eq!(tracks.len(), 0);
    assert_eq!(events.len(), 0);
}

// 测试目标：验证 `manager_clear_all_keeps_the_registry` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
#[test]
fn manager_clear_all_keeps_the_registry() {
    let manager = DataManager::new();
    let tracks = manager.register::<i64>(schema("track", ContainerKind::Array));
    let events = manager.register::<i64>(schema("events", ContainerKind::Array));
    tracks.insert(key([1, 0, 0, 0, 0, 0, 0, 0]), 1).unwrap();
    events.insert(key([1, 0, 0, 0, 0, 0, 0, 0]), 2).unwrap();

    let report = manager.clear_all_data();
    assert_eq!(report.total, 2);
    assert_eq!(tracks.len(), 0);
    assert_eq!(events.len(), 0);
    assert_eq!(manager.type_ids().len(), 2);
}

// 测试目标：验证 `manager_rejects_duplicate_type_targets` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
#[test]
fn manager_rejects_duplicate_type_targets() {
    let manager = DataManager::new();
    let tracks: TypeHandle<i64> = manager.register(schema("track", ContainerKind::Array));
    let filter = KeyFilter::new().eq(0, 1);
    assert_eq!(
        manager.clear_where_many(&[(tracks.id(), filter.clone()), (tracks.id(), filter)]),
        Err(DataError::DuplicateTypeTarget)
    );
}

// 测试目标：验证 `clear_where_types_applies_one_filter_to_every_type` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
#[test]
fn clear_where_types_applies_one_filter_to_every_type() {
    let manager = DataManager::new();
    let tracks = manager.register::<i64>(schema("track", ContainerKind::Array));
    let events = manager.register::<i64>(schema("events", ContainerKind::Array));
    let keep = key([2, 0, 0, 0, 0, 0, 0, 0]);
    let drop = key([1, 0, 0, 0, 0, 0, 0, 0]);
    tracks.insert(keep, 1).unwrap();
    tracks.insert(drop, 2).unwrap();
    events.insert(drop, 3).unwrap();

    let report = manager
        .clear_where_types(&[tracks.id(), events.id()], &KeyFilter::new().eq(0, 1))
        .unwrap();
    assert_eq!(report.total, 2);
    assert_eq!(tracks.len(), 1);
    assert_eq!(events.len(), 0);
}

// 测试目标：验证 `clear_where_many_validates_all_types_before_mutating` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
#[test]
fn clear_where_many_validates_all_types_before_mutating() {
    let manager = DataManager::new();
    let tracks = manager.register::<i64>(schema("track", ContainerKind::Array));
    let k = key([1, 0, 0, 0, 0, 0, 0, 0]);
    tracks.insert(k, 1).unwrap();

    let missing = data_access::TypeId(9999);
    let result = manager.clear_where_many(&[
        (tracks.id(), KeyFilter::new().eq(0, 1)),
        (missing, KeyFilter::new().eq(0, 1)),
    ]);
    assert_eq!(result, Err(DataError::TypeNotFound(missing)));
    assert_eq!(tracks.len(), 1);
}

// 测试目标：验证 `clear_type_by_id_clears_only_that_type` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
#[test]
fn clear_type_by_id_clears_only_that_type() {
    let manager = DataManager::new();
    let tracks = manager.register::<i64>(schema("track", ContainerKind::Array));
    let events = manager.register::<i64>(schema("events", ContainerKind::Array));
    tracks.insert(key([1, 0, 0, 0, 0, 0, 0, 0]), 1).unwrap();
    events.insert(key([1, 0, 0, 0, 0, 0, 0, 0]), 2).unwrap();

    assert_eq!(manager.clear_type_by_id(tracks.id()).unwrap(), 1);
    assert_eq!(tracks.len(), 0);
    assert_eq!(events.len(), 1);
}

// 测试目标：验证 `update_many_uses_one_lock_and_validates_keys_first` 的行为。
// 前置条件：创建独立的 DataManager，避免测试间共享状态。
// 输入：使用最小对象集与可辨识的 Key8。
// 执行：只调用 data_access 的公开接口。
// 预期：断言中的返回值、数量或版本成立。
// 约束：不依赖内部索引布局和遍历顺序之外的信息。
// 回归意义：如果失败，优先检查 CRUD、批量或清除语义。
#[test]
fn update_many_uses_one_lock_and_validates_keys_first() {
    let manager = DataManager::new();
    let tracks = manager.register::<i64>(schema("scalar", ContainerKind::Scalar));
    let a = key([1, 0, 0, 0, 0, 0, 0, 0]);
    let b = key([2, 0, 0, 0, 0, 0, 0, 0]);
    tracks.insert(a, 1).unwrap();
    tracks.insert(b, 2).unwrap();

    tracks
        .update_many(&[a, b], |_, value| *value += 10)
        .unwrap();
    assert_eq!(tracks.read_cloned(a).unwrap(), 11);
    assert_eq!(tracks.read_cloned(b).unwrap(), 12);

    let missing = key([3, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(
        tracks.update_many(&[a, missing], |_, value| *value = 0),
        Err(DataError::KeyNotFound)
    );
    assert_eq!(tracks.read_cloned(a).unwrap(), 11);
}
