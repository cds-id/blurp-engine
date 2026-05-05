use aws_sdk_s3::Client as S3Client;
use aws_sdk_s3::config::{Builder, Credentials, Region};
use aws_sdk_s3::primitives::ByteStream;
use blurp_core::BlurpConfig;
use uuid::Uuid;

pub struct MediaUploader {
    client: S3Client,
    bucket: String,
    cdn_url: String,
}

impl MediaUploader {
    pub fn new(config: &BlurpConfig) -> Self {
        let creds = Credentials::new(
            &config.storage.access_key,
            &config.storage.secret_key,
            None,
            None,
            "blurp-r2",
        );

        let s3_config = Builder::new()
            .endpoint_url(&config.storage.endpoint)
            .region(Region::new(config.storage.region.clone()))
            .credentials_provider(creds)
            .force_path_style(true)
            .behavior_version_latest()
            .build();

        let client = S3Client::from_conf(s3_config);

        Self {
            client,
            bucket: config.storage.bucket.clone(),
            cdn_url: config.storage.cdn_url.clone(),
        }
    }

    pub async fn upload(
        &self,
        data: Vec<u8>,
        content_type: &str,
        prefix: &str,
        extension: &str,
    ) -> Result<UploadResult, String> {
        let file_id = Uuid::now_v7();
        let key = format!("{}/{}.{}", prefix, file_id, extension);

        self.client
            .put_object()
            .bucket(&self.bucket)
            .key(&key)
            .body(ByteStream::from(data.clone()))
            .content_type(content_type)
            .send()
            .await
            .map_err(|e| format!("R2 upload failed: {}", e))?;

        let cdn_url = format!("{}/{}", self.cdn_url, key);

        Ok(UploadResult {
            key,
            cdn_url,
            size_bytes: data.len() as i32,
            content_type: content_type.to_string(),
        })
    }

    pub async fn delete(&self, key: &str) -> Result<(), String> {
        self.client
            .delete_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
            .map_err(|e| format!("R2 delete failed: {}", e))?;

        Ok(())
    }

    pub fn bucket(&self) -> &str {
        &self.bucket
    }
}

pub struct UploadResult {
    pub key: String,
    pub cdn_url: String,
    pub size_bytes: i32,
    pub content_type: String,
}
