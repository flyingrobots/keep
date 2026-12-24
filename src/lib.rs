#![deny(warnings)]
#![forbid(unsafe_code)]
#![warn(clippy::cargo)]
#![allow(
    clippy::multiple_crate_versions,
    reason = "the audited capability dependencies retain documented platform-only version overlap"
)]

//! Correctness-first content-addressed storage.
//!
//! Keep currently exposes exact logical byte and physical chunk identity,
//! deterministic streaming chunk detection, canonical flat-layout identity
//! and codecs, a capacity-bounded non-durable reference CAS, and explicit
//! immutable-segment writing and verified reading, canonical catalog
//! generations, platform-gated filesystem publication mechanics, bounded
//! immutable restart snapshots, typed store-initialization orchestration, and
//! production initialization for the admitted Linux ext4 and macOS APFS profiles. Recovery
//! inventory, name classification, bounded stage fingerprinting, exact
//! truncated-stage discard, and complete-stage valid-orphan recovery are
//! explicit. Exact next-head finalization now has a storage-independent
//! contract and a pinned writer-authorized filesystem adapter. Reusable-stage
//! continuation has a storage-independent planning and execution boundary plus
//! a pinned writer-authorized filesystem adapter. Core retention namespaces,
//! generations, realization policy, reconstruction anchors, and semantic roots
//! are validated; canonical in-memory root, manifest, and head encoding and
//! decoding, storage-independent expected-state transition planning,
//! deterministic bounded closure verification against a pinned catalog, and a
//! combined transition preflight proof and exact publication phase vocabulary
//! with a blocking storage capability port are available. Storage-independent
//! preparation binds preflight to exact canonical manifest and head successors.
//! Ordered publication revalidates authority, executes all durability phases,
//! and returns a complete receipt. The exact version-2 store-format marker has
//! canonical encoding, registered-definition admission, checksum verification,
//! and domain-separated identity. [`FilesystemStoreAdmission::initialize`]
//! creates a store directly under writer authority through a recoverable
//! state machine with one durable commit point; an interrupted call resumes
//! and every other nonempty root refuses before mutation. Filesystem
//! retention publication and complete-stage restart recovery are available.
//!
//! Incomplete retention stages require explicit disposition before recovery
//! effects; automatic disposal remains deferred. Execution failures preserve
//! their typed cause and distinguish known effects from uncertain effects or
//! durability. Writer authority coordinates cooperating writers in a managed
//! namespace; it does not isolate arbitrary out-of-band filesystem mutation.
//!
//! [`FilesystemRetentionSnapshot`] binds a catalog, retention head and manifest
//! under a shared reader fence and verifies selected roots on demand.
//! [`DurableStore`] composes that fenced view with authenticated reconstruction
//! and exact-range reads under explicit snapshot allocation limits.
//! [`VerificationReport`] names the subject, requested depth and established
//! evidence; unsupported depths refuse without downgrade or a partial report.
//!
//! [`GcRetirementIntent`] and [`GcRetirementReceipt`] have canonical encoders
//! and admitting decoders; no writer persists them and namespace admission
//! still refuses them on disk.
//!
//! Production durable ingestion, garbage collection and compaction remain
//! unimplemented here. Version-2 catalog publication runs only through the
//! retained-closure gate, which verifies every retained root against the
//! candidate catalog before any catalog mutation.

#[cfg(test)]
extern crate self as keep;

mod adapters;
mod authenticated_read;
mod blob;
mod catalog;
mod chunk;
#[cfg(any(test, feature = "adapter-conformance"))]
pub mod conformance;
mod gc;
mod layout;
mod pipeline;
mod profile;
mod retention;
mod segment_digest;
mod store;
mod verification;

pub use adapters::{ExpectedCatalog, ObservedCatalog, StoreExpectation, StoreExpectationMismatch};

pub use adapters::{
    DurableOutcome, DurableRangeReadReceipt, DurableReadError, DurableReconstructionReceipt,
    DurableSnapshot, DurableStore, DurableStoreError, DurableView,
};

#[cfg(any(test, feature = "repository-tasks"))]
#[doc(hidden)]
pub use adapters::StoreInitializationObserver;
pub use adapters::{
    AdmittedCatalog, AdmittedRecoveryStageBytes, AdmittedSegment, AdmittedSegmentRecord,
    AdmittedStoreFormatMarker, BlobIdBinaryParseError, BlobIdTextParseError, CanonicalCatalog,
    CanonicalLayoutRecord, CanonicalPublicationHead, CanonicalStoreFormatMarker,
    CatalogAdmissionError, CatalogAllocationPhase, CatalogDecodeError, CatalogEncodeError,
    CatalogEntryDecodeError, CatalogPublicationError, CatalogPublicationExpectation,
    CatalogPublicationOutcome, CatalogPublicationPhase, CatalogPublicationReadiness,
    CatalogPublicationReceipt, CatalogPublicationStorage, CatalogRestartArtifact,
    CatalogRestartByteLimit, CatalogRestartByteLimitError, CatalogRestartError,
    CatalogRestartPhase, CatalogRestartPolicy, CatalogSnapshot, CatalogSnapshotError,
    CatalogSuccessor, CatalogTransitionError, ChecksummedCatalog, ChecksummedPublicationHead,
    ChecksummedSegmentRecord, ClosedSegment, FilesystemCatalogPublicationError,
    FilesystemCatalogPublisher, FilesystemCatalogSnapshot, FilesystemRecoveryAdmission,
    FilesystemRecoveryInventoryReader, FilesystemRecoveryNextHeadFinalizationOpenError,
    FilesystemRecoveryNextHeadFinalizer, FilesystemRecoverySegmentResumeOpenError,
    FilesystemRecoverySegmentResumer, FilesystemRecoverySegmentStage,
    FilesystemRecoveryStageCompleter, FilesystemRecoveryStageCompletionOpenError,
    FilesystemRecoveryStageDiscardOpenError, FilesystemRecoveryStageDiscarder,
    FilesystemRecoveryStageError, FilesystemRetainedCatalogStages, FilesystemSegmentStage,
    FilesystemStoreAdmission, FilesystemStoreAdmissionError, FilesystemWriterLock,
    LayoutDecodeError, LayoutDecodePolicy, LayoutEncodeError, LayoutIdBinaryParseError,
    LayoutIdTextParseError, OpenedReusableSegment, PublicationHeadDecodeError,
    RecoveryCatalogStage, RecoveryCatalogStageError, RecoveryEntryName, RecoveryEntryNameError,
    RecoveryEntryRole, RecoveryInventory, RecoveryInventoryEntry, RecoveryInventoryError,
    RecoveryInventoryLimit, RecoveryInventoryLimitError, RecoveryInventoryOperation,
    RecoveryInventoryStorage, RecoveryNameClassificationError, RecoveryNameManifest,
    RecoveryNamedEntry, RecoveryNamespace, RecoveryNextHeadFinalizationError,
    RecoveryNextHeadFinalizationOutcome, RecoveryNextHeadFinalizationPlanError,
    RecoveryNextHeadFinalizationReadiness, RecoveryNextHeadFinalizationReceipt,
    RecoveryNextHeadFinalizationRequest, RecoveryNextHeadFinalizationStorage,
    RecoveryNextHeadFinalizationStorageError, RecoveryNextHeadFinalizationTarget,
    RecoveryNextHeadStage, RecoveryNextHeadStageError, RecoveryPoolNameError,
    RecoveryRequiredEntry, RecoverySegmentResumeError, RecoverySegmentResumePlanError,
    RecoverySegmentResumeRequest, RecoverySegmentResumeStorage, RecoverySegmentResumeStorageError,
    RecoverySegmentStage, RecoverySegmentStageError, RecoverySegmentTruncation, RecoveryStage,
    RecoveryStageAssessment, RecoveryStageAssessmentError, RecoveryStageByteAdmissionError,
    RecoveryStageCompletionError, RecoveryStageCompletionPlanError, RecoveryStageCompletionPool,
    RecoveryStageCompletionReceipt, RecoveryStageCompletionRequest, RecoveryStageCompletionStorage,
    RecoveryStageCompletionStorageError, RecoveryStageCompletionTarget, RecoveryStageDiscardError,
    RecoveryStageDiscardOutcome, RecoveryStageDiscardPlanError, RecoveryStageDiscardReason,
    RecoveryStageDiscardReceipt, RecoveryStageDiscardRequest, RecoveryStageDiscardStorage,
    RecoveryStageDiscardStorageError, RecoveryStageEvidence, RecoveryStageFingerprint,
    RecoveryStageFingerprintAlgorithm, RecoveryStageFingerprintError, RecoveryStageLength,
    RecoveryStageMetadata, RecoveryStageMetadataError, RecoveryStageNamespacePhase,
    RecoveryStageParent, RecoveryStagePoolOutcome, RecoveryStageSynchronizationOutcome,
    ReusableRecoverySegment, SealedSegment, SegmentDurabilityPhase, SegmentHeader,
    SegmentHeaderError, SegmentPublication, SegmentPublicationError, SegmentReadError,
    SegmentReadPolicy, SegmentRecordAdmissionError, SegmentRecordChecksum,
    SegmentRecordDecodeError, SegmentRecordHeader, SegmentRecordHeaderError, SegmentRecordIdentity,
    SegmentRecordLength, SegmentRecordLimit, SegmentRecordLimitError, SegmentRecordPayloadLength,
    SegmentRecords, SegmentSeal, SegmentSealError, SegmentStage, SegmentStageCreateError,
    SegmentWriteError, SegmentWritePhase, StagedSegment, StorageProfileIdParseError,
    StoreFormatDefinitionDigest, StoreFormatMarkerDecodeError, StoreFormatMarkerDigest,
    StoreInitialization, StoreInitializationBoundary, StoreInitializationDirectory,
    StoreInitializationError, StoreInitializationPhase, StoreInitializationPrefix,
    StoreInitializationRefusal, StoreRecordRefusal, WriterLockAcquireError, WriterLockAcquirePhase,
    admit_recovery_stage_bytes, assess_recovery_stage, classify_recovery_catalog_stage,
    classify_recovery_names, classify_recovery_next_head_stage, classify_recovery_segment_stage,
    execute_recovery_next_head_finalization, execute_recovery_segment_resume,
    execute_recovery_stage_completion, execute_recovery_stage_discard, fingerprint_recovery_stage,
    plan_recovery_next_head_finalization, plan_recovery_segment_resume,
    plan_recovery_stage_completion, plan_recovery_stage_discard, publish_catalog_generation,
    read_recovery_inventory,
};
pub use adapters::{
    AdmittedGcRetirementIntent, AdmittedGcRetirementReceipt, CanonicalGcRetirementIntent,
    CanonicalGcRetirementReceipt, CatalogSuccessorProofDigest, DispositionSetDigest, GcCandidate,
    GcCandidateSetDigest, GcRetirementIntent, GcRetirementIntentCoordinates,
    GcRetirementIntentDecodeError, GcRetirementIntentDigest, GcRetirementIntentEncodeError,
    GcRetirementIntentError, GcRetirementReceipt, GcRetirementReceiptDecodeError, PoolStateDigest,
    ReaderLockCoordinate, ReaderLockDevice, ReaderLockFile, ReaderLockIdentity, ReaderLockMount,
    SegmentPoolIdentityDigest, VerificationEvidenceDigest,
};
pub use adapters::{
    AdmittedRetentionManifest, AdmittedRetentionRoot, CanonicalRetentionHead,
    CanonicalRetentionManifest, CanonicalRetentionRoot, ChecksummedRetentionHead,
    FilesystemRetentionAuthorityError, FilesystemRetentionPublicationAuthority,
    FilesystemRetentionRecoveryError, FilesystemRetentionSnapshot,
    FilesystemRetentionSnapshotError, ObservedRetentionState, PreparedRetentionPublication,
    ReaderAttemptLimit, RetentionAuthorityDirectory, RetentionClosureVerificationError,
    RetentionCurrentStateRefusal, RetentionEffectDurability, RetentionFixedStage,
    RetentionHeadDecodeError, RetentionHeadStageAssessment, RetentionKnownEffect,
    RetentionManifestDecodeError, RetentionManifestEncodeError, RetentionManifestStageAssessment,
    RetentionNamespaceAdmission, RetentionNamespaceEffect, RetentionPool,
    RetentionPoolEntryObservation, RetentionPoolObservations, RetentionPublicationError,
    RetentionPublicationOutcome, RetentionPublicationPhase, RetentionPublicationPreparation,
    RetentionPublicationPreparationError, RetentionPublicationReceipt, RetentionPublicationStorage,
    RetentionRecordRefusal, RetentionRecoveryError, RetentionRecoveryEvidence,
    RetentionRecoveryOutcome, RetentionRecoveryPlan, RetentionRecoveryReceipt,
    RetentionRecoveryRefusal, RetentionRecoveryStep, RetentionRecoveryStorage,
    RetentionRootDecodeError, RetentionRootEncodeError, RetentionRootStageAssessment,
    RetentionSelectedRootRefusal, RetentionStageAssessment, RetentionStageAssessments,
    RetentionStorageBoundary, RetentionStorageError, RetentionStorageProgress,
    RetentionTransitionDisposition, RetentionTransitionError, RetentionTransitionPreflight,
    RetentionTransitionPreflightError, RetentionTransitionReadiness, RetentionViewError,
    RetentionViewSource, VerifiedRetentionClosure, assess_head_stage, assess_manifest_stage,
    assess_root_stage, collect_retention_view, collect_verification_view,
    execute_retention_publication, execute_retention_recovery, plan_retention_recovery,
    plan_retention_transition, preflight_retention_transition, prepare_retention_publication,
    verify_retention_closure,
};
#[cfg(any(test, feature = "repository-tasks"))]
#[doc(hidden)]
pub use adapters::{CatalogPublicationBoundary, CatalogPublicationObserver};
pub use adapters::{
    IngestionAllocation, IngestionError, PublishError, PublishedBlob, ReferenceStagedContent,
    ReferenceStore, ReferenceStoreCapacity, StagedBlob,
};
#[cfg(feature = "repository-tasks")]
#[doc(hidden)]
pub use adapters::{
    ObservedSegmentStage, SegmentStageDurabilityEvent, SegmentStageObservationRefusal,
    SegmentStageObserver,
};
pub use adapters::{
    PreservedRetentionManifest, RetainedCatalogPublicationError, RetainedCatalogPublicationReceipt,
    RetainedCatalogPublicationStorage, RetainedClosureAdmission, RetentionEvidencePhase,
    publish_retained_catalog_generation,
};
pub use adapters::{VerificationError, VerificationSource, verify_catalog_bytes, verify_segment};
pub use blob::{
    BlobHashError, BlobHasher, BlobId, BlobLength, BlobReadError, ByteLength, ByteOffset,
    ByteRange, ByteRangeError,
};
pub use catalog::{
    CatalogDigest, CatalogGeneration, CatalogGenerationError, CatalogLength, CatalogLengthError,
};
pub use chunk::{
    ChunkHashError, ChunkId, ChunkLength, ChunkOffset, ChunkSpan, ChunkingError, FastCdc,
};
pub use gc::{GcGeneration, GcGenerationError};
pub use layout::{
    AdmittedLayout, LayoutEntries, LayoutEntriesIter, LayoutEntry, LayoutEntryLimit,
    LayoutEntryLimitError, LayoutId, LayoutIdMismatch, LayoutRecordLength, LayoutValidationError,
    RangePlan, RangePlanError,
};
pub use pipeline::{
    CancellationFlag, CancellationSignal, CopyError, CopyReceipt, NeverCancelled, StreamConsumer,
    TransferBounds, TransferError, TransferReceipt, TransferSegment, TransferSink, TransferSource,
    TransferSourceError, TransferStop, TransferWindow, WriteSink, WriteSinkError, copy_layout,
    transfer_blob, transfer_layout, transfer_layout_range, transfer_range,
};
pub use profile::{
    ProfileBoundary, RegisteredStorageProfile, StorageProfileAdmissionError, StorageProfileId,
};
pub use retention::{
    LivenessGeneration, LivenessGenerationError, RegisteredRetentionProfile, RetentionAnchor,
    RetentionAnchorSetDigest, RetentionClosureCounter, RetentionClosureDigest,
    RetentionClosureLimit, RetentionClosureLimitError, RetentionClosureLimits,
    RetentionClosureUsage, RetentionGenerationExpectation, RetentionHead, RetentionHeadError,
    RetentionManifest, RetentionManifestDigest, RetentionManifestEntry, RetentionManifestError,
    RetentionManifestLength, RetentionManifestLengthError, RetentionNamespace,
    RetentionNamespaceDigest, RetentionNamespaceError, RetentionPolicy,
    RetentionProfileAdmissionError, RetentionRoot, RetentionRootDigest, RetentionRootError,
    RetentionViewCoordinates, RootGeneration, RootGenerationError,
};
pub use segment_digest::SegmentDigest;
pub use store::{
    CommitReceipt, ContentReads, ContentStaging, StagedByteLimit, StagedContent, StagingLimits,
};
pub use verification::{
    VerificationDepth, VerificationObservation, VerificationRefusal, VerificationReport,
    VerificationSubject, VerifiedSubject,
};

pub use adapters::{RangeReadError, ReconstructionError};
pub use authenticated_read::{ChunkVerificationError, RangeReadReceipt, ReconstructionReceipt};

pub use adapters::{
    EntrySpellingMismatch, ExactRecordRefusal, Ext4JournalObservation, FilesystemEntryIdentity,
    FilesystemEntryKind, FilesystemMountRefusal, FilesystemNamespaceRefusal,
    FilesystemOperationRefusal, FilesystemProfileRefusal, ReaderFenceRefusal,
};
