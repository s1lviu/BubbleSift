-- Read only metadata. Each result in the UI is one message, including albums.
SELECT m.ROWID, m.guid, m.date, c.ROWID,
       CASE WHEN :names THEN COALESCE(NULLIF(c.display_name,''),c.chat_identifier,'') ELSE '' END,
       a.ROWID, COALESCE(a.total_bytes,0), COALESCE(a.mime_type,''), COALESCE(a.uti,''),
       CASE WHEN :names THEN COALESCE(a.transfer_name,'') ELSE '' END,
       length(COALESCE(a.ck_record_id,'')) > 0, m.is_from_me
FROM message m
JOIN chat_message_join j ON j.message_id=m.ROWID
JOIN chat c ON c.ROWID=j.chat_id
LEFT JOIN message_attachment_join x ON x.message_id=m.ROWID
LEFT JOIN attachment a ON a.ROWID=x.attachment_id
WHERE (m.is_from_me=0 OR (m.is_from_me=1 AND m.is_sent=1)) AND m.is_finished=1 AND m.error=0
  AND m.is_system_message=0 AND m.is_service_message=0 AND m.item_type=0
  AND COALESCE(m.associated_message_type,0)=0 AND COALESCE(m.date_retracted,0)=0
  AND m.date>0
  AND m.ROWID NOT IN (SELECT message_id FROM chat_recoverable_message_join WHERE message_id IS NOT NULL)
  AND m.ROWID NOT IN (SELECT message_id FROM recoverable_message_part WHERE message_id IS NOT NULL)
  AND m.guid NOT IN (SELECT guid FROM deleted_messages WHERE guid IS NOT NULL)
  AND m.guid NOT IN (SELECT guid FROM sync_deleted_messages WHERE guid IS NOT NULL)
  AND ((x.attachment_id IS NULL AND m.cache_has_attachments=0)
       OR (a.ROWID IS NOT NULL AND a.hide_attachment=0
           AND a.guid NOT IN (SELECT guid FROM sync_deleted_attachments WHERE guid IS NOT NULL)))
