import React, {useState} from 'react';
import {Modal, Pressable, ScrollView, StyleSheet, Text, useWindowDimensions, View} from 'react-native';
import {markNotificationsRead, openNotification, useRealtime} from '../lib/realtime';
import {notificationCopy, notificationKind, notificationKindLabel} from '../lib/socialUi';
import {colors} from '../lib/theme';

export default function NotificationBell() {
  const {notifications, conversations, interests, unreadNotificationIds, unreadNotificationCount} = useRealtime();
  const {width, height} = useWindowDimensions();
  const [open, setOpen] = useState(false);
  const [filter, setFilter] = useState<'all' | 'unread'>('all');
  const recent = [...notifications].reverse();
  const visible = filter === 'unread' ? recent.filter(n => unreadNotificationIds.has(n.id)) : recent;
  return <View>
    <Pressable accessibilityRole="button" accessibilityLabel={`Notifications drawer with ${unreadNotificationCount} unread`}
      accessibilityState={{expanded:open}} onPress={() => setOpen(true)} style={s.bell}>
      <Text style={s.bellIcon}>🔔</Text>
      {unreadNotificationCount > 0 && <View style={s.count}><Text style={s.countText}>{unreadNotificationCount > 9 ? '9+' : unreadNotificationCount}</Text></View>}
    </Pressable>
    <Modal visible={open} transparent animationType="fade" onRequestClose={() => setOpen(false)}>
      <View style={s.overlay}>
        <Pressable accessibilityRole="button" accessibilityLabel="Close notifications" style={StyleSheet.absoluteFill} onPress={() => setOpen(false)} />
        <View accessibilityViewIsModal testID="notification-drawer" style={[s.drawer,{width:Math.min(420,width-32),maxHeight:height-110}]}>
          <View style={s.header}>
            <Text style={s.heading}>Notifications</Text>
            <Pressable accessibilityRole="button" accessibilityLabel="Close notification drawer" onPress={() => setOpen(false)} style={s.control}><Text style={s.close}>✕</Text></Pressable>
          </View>
          <View style={s.tools}>
            {(['all','unread'] as const).map(value => <Pressable key={value} accessibilityRole="button" accessibilityState={{selected:filter===value}}
              accessibilityLabel={value === 'all' ? 'Show all notifications' : 'Show unread notifications only'} style={[s.tab,filter===value&&s.activeTab]} onPress={() => setFilter(value)}>
              <Text style={[s.tabText,filter===value&&s.activeTabText]}>{value === 'all' ? 'All' : 'Unread'} ({value === 'all' ? notifications.length : unreadNotificationCount})</Text>
            </Pressable>)}
            {!!unreadNotificationCount && <Pressable accessibilityRole="button" accessibilityLabel="Mark all notifications as read" onPress={() => void markNotificationsRead([...unreadNotificationIds])} style={s.control}><Text style={s.mark}>Mark all read</Text></Pressable>}
          </View>
          <ScrollView style={s.list} contentContainerStyle={{paddingBottom:8}}>
            {!visible.length && <Text style={s.empty}>{filter === 'unread' ? 'You’re all caught up.' : 'Your notices and messages will appear here.'}</Text>}
            {visible.map(notification => {
              const unread = unreadNotificationIds.has(notification.id);
              const label = notificationCopy(notification,conversations,interests);
              return <Pressable key={notification.id} accessibilityRole="button" accessibilityLabel={`Notification: ${label}`}
                style={[s.row,unread&&s.unread]} onPress={() => {openNotification(notification);setOpen(false);}}>
                <View style={s.rowHeader}><Text style={s.kind}>{notificationKindLabel(notificationKind(notification))}</Text>{unread&&<Text style={s.dot}>●</Text>}</View>
                <Text style={[s.body,unread&&s.bodyUnread]}>{label}</Text>
                <Text style={s.time}>{new Date(notification.created_at).toLocaleString()}</Text>
              </Pressable>;
            })}
          </ScrollView>
        </View>
      </View>
    </Modal>
  </View>;
}
const s = StyleSheet.create({
  bell:{width:42,height:42,borderRadius:21,borderWidth:1,borderColor:colors.line,alignItems:'center',justifyContent:'center',backgroundColor:colors.surface},
  bellIcon:{fontSize:20,color:colors.ink},
  count:{position:'absolute',right:-2,top:-3,minWidth:18,height:18,paddingHorizontal:4,borderRadius:10,backgroundColor:colors.coralText,alignItems:'center',justifyContent:'center'},
  countText:{fontSize:10,color:colors.white,fontWeight:'700'},
  overlay:{flex:1,backgroundColor:'rgba(40,38,35,0.22)',alignItems:'flex-end',padding:16,paddingTop:76},
  drawer:{backgroundColor:colors.surface,borderWidth:1,borderColor:colors.line,borderRadius:22,padding:16,flexShrink:1},
  header:{flexDirection:'row',justifyContent:'space-between',alignItems:'center'},
  heading:{fontSize:22,color:colors.ink,fontWeight:'600'}, close:{fontSize:18,color:colors.ink},
  control:{minHeight:44,padding:10,alignItems:'center',justifyContent:'center'},
  tools:{flexDirection:'row',flexWrap:'wrap',alignItems:'center',gap:6,marginVertical:10},
  tab:{borderRadius:20,paddingVertical:10,paddingHorizontal:14,backgroundColor:colors.surfaceSubtle}, activeTab:{backgroundColor:colors.primary},
  tabText:{fontSize:12,color:colors.inkSecondary},activeTabText:{color:colors.white},mark:{fontSize:11,color:colors.coralText},
  list:{flexShrink:1,minHeight:0},empty:{paddingVertical:30,color:colors.inkSecondary,fontSize:14,lineHeight:22},
  row:{padding:14,borderRadius:14,marginBottom:6,borderWidth:1,borderColor:colors.lineSoft},unread:{backgroundColor:colors.surfaceWarm},
  rowHeader:{flexDirection:'row',justifyContent:'space-between',alignItems:'center',marginBottom:8},
  kind:{fontSize:10,fontWeight:'700',letterSpacing:0.8,color:colors.coralText},dot:{color:colors.coralText,fontSize:10},
  body:{fontSize:14,lineHeight:22,color:colors.inkSecondary},bodyUnread:{color:colors.ink,fontWeight:'600'},time:{fontSize:10,color:colors.inkSecondary,marginTop:8},
});
