//! This module owns the public re-export surface of the adapters layer.

pub use super::admitted_catalog::AdmittedCatalog;
pub use super::admitted_recovery_stage_bytes::AdmittedRecoveryStageBytes;
pub use super::admitted_segment::AdmittedSegment;
pub use super::admitted_segment_record::AdmittedSegmentRecord;
pub use super::blob_id_binary_error::BlobIdBinaryParseError;
pub use super::blob_id_text_error::BlobIdTextParseError;
pub use super::canonical_catalog::CanonicalCatalog;
pub use super::canonical_publication_head::CanonicalPublicationHead;
pub use super::catalog_admission_error::CatalogAdmissionError;
pub use super::catalog_allocation_phase::CatalogAllocationPhase;
pub use super::catalog_decode_error::CatalogDecodeError;
pub use super::catalog_encode_error::CatalogEncodeError;
pub use super::catalog_entry_decode_error::CatalogEntryDecodeError;
pub use super::catalog_publication::publish_catalog_generation;
pub use super::catalog_publication_error::CatalogPublicationError;
pub use super::catalog_publication_expectation::CatalogPublicationExpectation;
pub use super::catalog_publication_outcome::CatalogPublicationOutcome;
pub use super::catalog_publication_phase::CatalogPublicationPhase;
pub use super::catalog_publication_readiness::CatalogPublicationReadiness;
pub use super::catalog_publication_receipt::CatalogPublicationReceipt;
pub use super::catalog_publication_storage::CatalogPublicationStorage;
pub use super::catalog_restart_artifact::CatalogRestartArtifact;
pub use super::catalog_restart_byte_limit::{
    CatalogRestartByteLimit, CatalogRestartByteLimitError,
};
pub use super::catalog_restart_error::CatalogRestartError;
pub use super::catalog_restart_phase::CatalogRestartPhase;
pub use super::catalog_restart_policy::CatalogRestartPolicy;
pub use super::catalog_snapshot::CatalogSnapshot;
pub use super::catalog_snapshot_error::CatalogSnapshotError;
pub use super::catalog_successor::CatalogSuccessor;
pub use super::catalog_transition_error::CatalogTransitionError;
pub use super::checksummed_catalog::ChecksummedCatalog;
pub use super::checksummed_publication_head::ChecksummedPublicationHead;
pub use super::checksummed_segment_record::ChecksummedSegmentRecord;
pub use super::closed_segment::ClosedSegment;
pub use super::filesystem_catalog_publication_error::FilesystemCatalogPublicationError;
pub use super::filesystem_catalog_publisher::FilesystemCatalogPublisher;
pub use super::filesystem_catalog_snapshot::FilesystemCatalogSnapshot;
pub use super::filesystem_recovery_admission::FilesystemRecoveryAdmission;
pub use super::filesystem_recovery_inventory_reader::FilesystemRecoveryInventoryReader;
pub use super::filesystem_recovery_next_head_finalization_open_error::FilesystemRecoveryNextHeadFinalizationOpenError;
pub use super::filesystem_recovery_next_head_finalizer::FilesystemRecoveryNextHeadFinalizer;
pub use super::filesystem_recovery_segment_resume_open_error::FilesystemRecoverySegmentResumeOpenError;
pub use super::filesystem_recovery_segment_resumer::FilesystemRecoverySegmentResumer;
pub use super::filesystem_recovery_segment_stage::FilesystemRecoverySegmentStage;
pub use super::filesystem_recovery_stage_completer::FilesystemRecoveryStageCompleter;
pub use super::filesystem_recovery_stage_completion_open_error::FilesystemRecoveryStageCompletionOpenError;
pub use super::filesystem_recovery_stage_discard_open_error::FilesystemRecoveryStageDiscardOpenError;
pub use super::filesystem_recovery_stage_discarder::FilesystemRecoveryStageDiscarder;
pub use super::filesystem_recovery_stage_error::{
    FilesystemRecoveryStageError, RecoveryStageNamespacePhase,
};
pub use super::filesystem_retained_catalog_stages::FilesystemRetainedCatalogStages;
#[cfg(any(test, feature = "repository-tasks"))]
pub use super::filesystem_retained_catalog_stages::{
    CatalogPublicationBoundary, CatalogPublicationObserver,
};
pub use super::filesystem_segment_stage::FilesystemSegmentStage;
pub use super::filesystem_store_admission::FilesystemStoreAdmission;
pub use super::filesystem_store_admission_error::FilesystemStoreAdmissionError;
pub use super::filesystem_store_record_refusal::StoreRecordRefusal;
pub use super::filesystem_writer_lock::FilesystemWriterLock;
pub use super::gc::*;
pub use super::layout_decode_error::LayoutDecodeError;
pub use super::layout_decode_policy::LayoutDecodePolicy;
pub use super::layout_encode_error::LayoutEncodeError;
pub use super::layout_id_binary_error::LayoutIdBinaryParseError;
pub use super::layout_id_text_error::LayoutIdTextParseError;
pub use super::layout_record::CanonicalLayoutRecord;
#[cfg(feature = "repository-tasks")]
pub use super::observed_segment_stage::ObservedSegmentStage;
pub use super::opened_reusable_segment::OpenedReusableSegment;
pub use super::publication_head_decode_error::PublicationHeadDecodeError;
pub use super::recovery::*;
pub use super::reference::{
    IngestionAllocation, IngestionError, PublishError, PublishedBlob, ReferenceStagedContent,
    ReferenceStore, ReferenceStoreCapacity, StagedBlob,
};
pub use super::retained_catalog_publication::{
    PreservedRetentionManifest, RetainedCatalogPublicationError, RetainedCatalogPublicationReceipt,
    RetainedCatalogPublicationStorage, RetainedClosureAdmission, RetentionEvidencePhase,
    publish_retained_catalog_generation,
};
pub use super::retention::*;
pub use super::sealed_segment::SealedSegment;
pub use super::segment_header::SegmentHeader;
pub use super::segment_header_error::SegmentHeaderError;
pub use super::segment_publication::SegmentPublication;
pub use super::segment_publication_error::SegmentPublicationError;
pub use super::segment_read_error::SegmentReadError;
pub use super::segment_read_policy::SegmentReadPolicy;
pub use super::segment_record_admission_error::SegmentRecordAdmissionError;
pub use super::segment_record_checksum::SegmentRecordChecksum;
pub use super::segment_record_decode_error::SegmentRecordDecodeError;
pub use super::segment_record_header::SegmentRecordHeader;
pub use super::segment_record_header_error::SegmentRecordHeaderError;
pub use super::segment_record_identity::SegmentRecordIdentity;
pub use super::segment_record_length::SegmentRecordLength;
pub use super::segment_record_limit::{SegmentRecordLimit, SegmentRecordLimitError};
pub use super::segment_record_payload_length::SegmentRecordPayloadLength;
pub use super::segment_records::SegmentRecords;
pub use super::segment_seal::SegmentSeal;
pub use super::segment_seal_error::SegmentSealError;
pub use super::segment_stage::SegmentStage;
pub use super::segment_stage_create_error::SegmentStageCreateError;
#[cfg(feature = "repository-tasks")]
pub use super::segment_stage_observer::{SegmentStageDurabilityEvent, SegmentStageObserver};
pub use super::segment_write_error::SegmentWriteError;
pub use super::segment_write_phase::{SegmentDurabilityPhase, SegmentWritePhase};
pub use super::staged_segment::StagedSegment;
pub use super::storage_profile_id_text_error::StorageProfileIdParseError;
pub use super::store_expectation::{
    ExpectedCatalog, ObservedCatalog, StoreExpectation, StoreExpectationMismatch,
};
pub use super::store_format::*;
#[cfg(any(test, feature = "repository-tasks"))]
pub use super::store_initialization::StoreInitializationObserver;
pub use super::store_initialization::{
    StoreInitialization, StoreInitializationBoundary, StoreInitializationDirectory,
    StoreInitializationError, StoreInitializationPhase, StoreInitializationPrefix,
    StoreInitializationRefusal,
};
pub use super::writer_lock_acquire_error::WriterLockAcquireError;
pub use super::writer_lock_acquire_phase::WriterLockAcquirePhase;
pub(super) use crate::segment_digest::SegmentDigest;

pub use super::filesystem_entry_identity::FilesystemEntryIdentity;
pub use super::filesystem_entry_spelling::EntrySpellingMismatch;
pub use super::filesystem_exact_record::ExactRecordRefusal;
pub use super::filesystem_mount_refusal::FilesystemMountRefusal;
pub use super::filesystem_namespace_refusal::{FilesystemEntryKind, FilesystemNamespaceRefusal};
pub use super::filesystem_operation_refusal::FilesystemOperationRefusal;
pub use super::filesystem_profile_refusal::{Ext4JournalObservation, FilesystemProfileRefusal};
pub use super::reader_fence_refusal::ReaderFenceRefusal;
#[cfg(feature = "repository-tasks")]
pub use super::segment_stage_observation_refusal::SegmentStageObservationRefusal;
