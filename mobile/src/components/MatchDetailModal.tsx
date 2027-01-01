import React from 'react';
import {
  ActivityIndicator,
  Image,
  Modal,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  View,
} from 'react-native';
import { attributeLabel, NormalizedMatch, percentage } from '../lib/persona';
import { FALLBACK_PHOTO, photoCardUrl } from '../lib/media';
import { colors, fontFamilies, brutalShadow } from '../design';

type Props = {
  match: NormalizedMatch | null;
  noticed: boolean;
  sendingNotice: boolean;
  noticeError?: string;
  locked?: boolean;
  onClose: () => void;
  onNotice: (match: NormalizedMatch) => void;
};

export default function MatchDetailModal({
  match,
  noticed,
  sendingNotice,
  noticeError = '',
  locked = false,
  onClose,
  onNotice,
}: Props) {
  return (
    <Modal visible={!!match} animationType="slide" transparent onRequestClose={onClose}>
      <View style={styles.modalBackdrop}>
        <View style={[styles.modalCard, brutalShadow]}>
          {match && (
            <>
              <View style={styles.modalPhotoWrap}>
                <Image
                  source={{ uri: photoCardUrl(match.photos?.[0]) || FALLBACK_PHOTO }}
                  style={styles.modalPhoto}
                  resizeMode="cover"
                />
                <Pressable
                  onPress={onClose}
                  style={styles.modalCloseButton}
                  accessibilityRole="button"
                  accessibilityLabel="ปิด"
                >
                  <Text style={styles.modalCloseText}>✕</Text>
                </Pressable>
                <View style={styles.modalPhotoOverlay}>
                  <Text style={styles.modalName} numberOfLines={1}>
                    {match.display_name}
                  </Text>
                  {!!match.profile.mbti_type && (
                    <Text style={styles.modalMode}>MBTI · {match.profile.mbti_type}</Text>
                  )}
                  <Text style={styles.modalFit}>{match.ranking_available === false ? 'ผ่านเงื่อนไขที่ระบุ · ยังไม่มีคะแนนจัดอันดับ' : `🎯 ตรงกับสเปคที่ระบุ ${percentage(match.score)}`}</Text>
                  {!!match.assessment_mode && (
                    <Text style={styles.modalMode}>
                      {match.assessment_mode === 'eligibility_only'
                        ? 'ยังไม่มีความชอบเพิ่มเติมให้ประเมินความเข้ากัน'
                        : match.assessment_mode === 'one_sided'
                        ? 'ประเมินฝ่ายเดียว · อีกฝ่ายยังไม่ได้ระบุสเปค'
                        : 'ประเมินสองฝ่าย · จากสเปคของทั้งสองคน'}
                    </Text>
                  )}
                </View>
              </View>

              <ScrollView style={styles.modalBody} contentContainerStyle={styles.modalBodyContent}>
                <Text style={styles.modalSectionTitle}>ทำไมถึงแมตช์</Text>
                {match.why_matched && match.why_matched.length > 0 ? (
                  match.why_matched.slice(0, 6).map((reason, i) => (
                    <View key={i} style={styles.reasonRow}>
                      <Text style={styles.reasonBullet}>✓</Text>
                      <Text style={styles.reasonText}>{reason}</Text>
                    </View>
                  ))
                ) : (
                  <Text style={styles.reasonText}>ตรงกับความชอบและสไตล์ที่แกบอก Hashtag ไว้</Text>
                )}

                {!!match.shared_attributes?.length && (
                  <>
                    <Text style={styles.modalSectionTitle}>เรื่องที่ตรงกัน</Text>
                    <View style={styles.tagWrap}>
                      {match.shared_attributes.slice(0, 8).map((attr, i) => (
                        <View key={i} style={styles.tag}>
                          <Text style={styles.tagText}>
                            {attributeLabel(attr.attribute)}: {attr.value}
                          </Text>
                        </View>
                      ))}
                    </View>
                  </>
                )}

                {!!match.bio && (
                  <>
                    <Text style={styles.modalSectionTitle}>เกี่ยวกับคนนี้</Text>
                    <Text style={styles.bioText}>{match.bio}</Text>
                  </>
                )}
              </ScrollView>

              <View style={styles.modalFooter}>
                {!!noticeError && !noticed && (
                  <Text style={styles.noticeErrorText}>{noticeError}</Text>
                )}
                <Pressable
                  testID={`notice-match-${match.user_id}`}
                  accessibilityRole="button"
                  accessibilityLabel={`ส่ง Notice ถึง ${match.display_name}`}
                  onPress={() => onNotice(match)}
                  disabled={noticed || sendingNotice}
                  style={[styles.noticeButton, noticed && styles.noticeButtonDone]}
                >
                  {sendingNotice ? (
                    <ActivityIndicator size="small" color={colors.white} />
                  ) : (
                    <Text style={styles.noticeButtonText}>
                      {noticed
                        ? '✓ ส่ง Notice แล้ว'
                        : locked
                          ? '🔒 ส่ง Notice (Pro)'
                          : noticeError
                            ? '↻ ลองส่งอีกครั้ง'
                            : '🏹 ส่ง Notice เลย'}
                    </Text>
                  )}
                </Pressable>
              </View>
            </>
          )}
        </View>
      </View>
    </Modal>
  );
}

const styles = StyleSheet.create({
  modalBackdrop: {
    flex: 1,
    backgroundColor: 'rgba(28,28,30,0.45)',
    justifyContent: 'flex-end',
  },
  modalCard: {
    backgroundColor: colors.surface,
    borderTopLeftRadius: 26,
    borderTopRightRadius: 26,
    maxHeight: '88%',
    overflow: 'hidden',
  },
  modalPhotoWrap: {
    position: 'relative',
  },
  modalPhoto: {
    width: '100%',
    height: 330,
    backgroundColor: colors.surfaceSubtle,
  },
  modalCloseButton: {
    position: 'absolute',
    top: 14,
    right: 14,
    width: 34,
    height: 34,
    borderRadius: 17,
    backgroundColor: 'rgba(255,255,255,0.92)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  modalCloseText: {
    fontSize: 14,
    color: colors.textSecondary,
    fontWeight: '600',
  },
  modalPhotoOverlay: {
    position: 'absolute',
    left: 0,
    right: 0,
    bottom: 0,
    paddingHorizontal: 18,
    paddingTop: 26,
    paddingBottom: 14,
    backgroundColor: 'rgba(25,23,21,0.6)',
  },
  modalName: {
    fontFamily: fontFamilies.serif,
    fontSize: 24,
    fontWeight: '700',
    color: colors.white,
  },
  modalFit: {
    fontSize: 12,
    color: 'rgba(255,255,255,0.88)',
    marginTop: 3,
    fontWeight: '600',
  },
  modalMode: {
    fontSize: 11,
    color: 'rgba(255,255,255,0.7)',
    marginTop: 2,
    fontWeight: '500',
  },
  modalBody: {
    flexGrow: 0,
  },
  modalBodyContent: {
    padding: 18,
    paddingBottom: 8,
  },
  modalSectionTitle: {
    fontSize: 14,
    fontWeight: '700',
    color: colors.text,
    marginBottom: 8,
    marginTop: 6,
  },
  reasonRow: {
    flexDirection: 'row',
    alignItems: 'flex-start',
    gap: 8,
    marginBottom: 7,
  },
  reasonBullet: {
    color: colors.success,
    fontWeight: '700',
    fontSize: 13,
    lineHeight: 19,
  },
  reasonText: {
    fontSize: 13,
    color: colors.textSecondary,
    lineHeight: 19,
    flex: 1,
  },
  tagWrap: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 8,
  },
  tag: {
    backgroundColor: colors.coralTint,
    borderWidth: 1,
    borderColor: colors.goldBorder,
    paddingHorizontal: 11,
    paddingVertical: 6,
    borderRadius: 999,
  },
  tagText: {
    fontSize: 12,
    color: colors.coralText,
    fontWeight: '500',
  },
  bioText: {
    fontSize: 13,
    color: colors.textSecondary,
    lineHeight: 20,
  },
  modalFooter: {
    padding: 18,
    borderTopWidth: StyleSheet.hairlineWidth,
    borderTopColor: colors.border,
  },
  noticeButton: {
    backgroundColor: colors.coral,
    paddingVertical: 15,
    borderRadius: 999,
    alignItems: 'center',
  },
  noticeButtonDone: {
    backgroundColor: colors.success,
  },
  noticeErrorText: {
    color: colors.error,
    fontSize: 13,
    fontWeight: '600',
    textAlign: 'center',
    marginBottom: 10,
  },
  noticeButtonText: {
    color: colors.white,
    fontWeight: '700',
    fontSize: 15,
  },
});