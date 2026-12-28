## gem-server

Run `gem-server ~/catalog` on the isolated quartz LAN. Only packages in that file can be served. Requests use a zero-padded 32-byte filename and the reply begins with a little-endian u32 byte count. Zero means missing. The client acknowledges each 1024-byte chunk and the final short chunk with byte 1.
