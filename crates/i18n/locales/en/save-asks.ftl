### Saving over a text another program wrote (SPEC-0026 behaviours 7 to 9).

save-asks-file = Not saved: another program changed { $file }. Your text is still here
save-asks-host = Not saved: { $file } was changed on { $host } in the meantime. Your text is still here
save-asks-gone = Not saved: { $file } is no longer in its folder. Your text is still here
save-asks-by-itself = { $more ->
    [0] Not saved automatically: another program changed { $file }. Your text is still here
    [one] Not saved automatically: { $file }, which another program changed, and { $more } more file. Your text is still here
   *[other] Not saved automatically: { $file }, which another program changed, and { $more } more files. Your text is still here
}
save-asks-unread = Not saved: { $file } changed, and its other version could not be read: { $why }
save-asks-noted = Another program changed this file too: saving asks first
save-asks-compare = Compare
save-asks-overwrite = Overwrite
save-asks-write = Write It Again
save-asks-load = Load the Other Version
save-asks-cancel = Cancel
save-asks-decide = Decide…
save-asks-loaded = { $file } shows the other version now. Undo brings your text back
save-asks-overwritten = { $file } saved over the other version
save-asks-theirs = Other version
save-asks-mine = Your text
