//! 图床配置的校验与日志测试。

use super::*;


#[test]
fn provider_ids_are_unique_and_stable() {
    let mut ids: Vec<_> = Provider::ALL.iter().map(|p| p.id()).collect();
    let n = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), n, "provider id 必须唯一");
}

#[test]
fn cos_form_reports_missing_in_field_order() {
    let mut s = ImageHostSettings::default();
    // 只填 SecretId，其余必填项按顺序报出来
    s.form_mut(Provider::TencentCos)
        .set("secretId", "AKIDxxx".into());
    let f = s.form(Provider::TencentCos).unwrap();
    assert_eq!(
        f.missing(Provider::TencentCos),
        vec!["secretKey", "bucket", "region"]
    );
}

#[test]
fn filled_form_is_valid_and_optional_fields_ignored() {
    let mut s = ImageHostSettings::default();
    let f = s.form_mut(Provider::TencentCos);
    f.set("secretId", "a".into());
    f.set("secretKey", "b".into());
    f.set("bucket", "c".into());
    f.set("region", "d".into());
    assert!(s.form(Provider::TencentCos).unwrap().is_valid(Provider::TencentCos));
}

#[test]
fn default_settings_have_every_provider_and_all_off() {
    let s = ImageHostSettings::default();
    assert_eq!(s.forms.len(), Provider::ALL.len());
    assert!(s.enabled().is_empty());
    assert!(!s.markdown_link);
}

#[test]
fn s3_r2_custom_field_keys_match_the_real_app() {
    // 真机滚到底逐框核对（2026-12-06）：
    // S3 = 7 框（比 COS 多「可选 Endpoint」）
    // R2 = 6 框（没有可选 Endpoint，多了「账户 ID」）
    // 自定义 HTTP = 4 框（只有上传接口必填）
    let keys = |p: Provider| -> Vec<&'static str> {
        p.fields().iter().map(|f| f.key).collect()
    };
    assert_eq!(
        keys(Provider::AmazonS3),
        vec![
            "accessKeyId",
            "secretAccessKey",
            "bucket",
            "region",
            "endpoint",
            "path",
            "customUrl"
        ]
    );
    assert_eq!(
        keys(Provider::CloudflareR2),
        vec![
            "accessKeyId",
            "secretAccessKey",
            "accountId",
            "bucket",
            "path",
            "customUrl"
        ]
    );
    assert_eq!(
        keys(Provider::CustomHttp),
        vec!["endpoint", "fileField", "headers", "urlPath"]
    );
    // R2 的 Access Key ID 是密文但没眼睛；S3 的是明文。
    let r2 = Provider::CloudflareR2.fields()[0];
    assert!(r2.secret && !r2.eye);
    let s3 = Provider::AmazonS3.fields()[0];
    assert!(!s3.secret);
    // 自定义 HTTP 只有上传接口必填
    let req: Vec<&'static str> = Provider::CustomHttp
        .fields()
        .iter()
        .filter(|f| f.required)
        .map(|f| f.key)
        .collect();
    assert_eq!(req, vec!["endpoint"]);
    // 必填集合与真机日志一致
    assert_eq!(
        Provider::CloudflareR2
            .fields()
            .iter()
            .filter(|f| f.required)
            .map(|f| f.key)
            .collect::<Vec<_>>(),
        vec!["accessKeyId", "secretAccessKey", "accountId", "bucket"]
    );
}

#[test]
fn qiniu_and_oss_field_keys_match_the_real_app() {
    // 真机逐个打开核对过的字段顺序（2026-12-06）：
    // 七牛 = accessKey / secretKey / bucket / domain / region / path
    // 阿里云 = accessKeyId / accessKeySecret / bucket / endpointRegion / path / customUrl
    let keys = |p: Provider| -> Vec<&'static str> {
        p.fields().iter().map(|f| f.key).collect()
    };
    assert_eq!(
        keys(Provider::QiniuKodo),
        vec!["accessKey", "secretKey", "bucket", "domain", "region", "path"]
    );
    assert_eq!(
        keys(Provider::AliyunOss),
        vec![
            "accessKeyId",
            "accessKeySecret",
            "bucket",
            "endpointRegion",
            "path",
            "customUrl"
        ]
    );
    // 七牛的 AccessKey 在真机上是密文（显示为圆点），别写成明文
    assert!(Provider::QiniuKodo.fields()[0].secret);
    assert!(!Provider::AliyunOss.fields()[0].secret);
}

#[test]
fn log_stamp_pads_to_two_digits() {
    assert_eq!(log_stamp(9915), "[02:45:15]");
    assert_eq!(log_stamp(0), "[00:00:00]");
}
