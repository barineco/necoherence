%% SPDX-FileCopyrightText: 2026 barineco
%% SPDX-License-Identifier: MIT

-module(necoherence_semantic_generation_native).
-export([sha256_utf8/1, sha256_bytes/1, encode_bytes/1, gunzip_single_member/2, utf8_from_bytes/1]).

sha256_utf8(Text) ->
    list_to_binary(string:lowercase(binary_to_list(binary:encode_hex(crypto:hash(sha256, Text))))).

sha256_bytes(Bytes) when is_binary(Bytes) ->
    list_to_binary(string:lowercase(binary_to_list(binary:encode_hex(crypto:hash(sha256, Bytes))))).

encode_bytes(Bytes) ->
    try {ok, base64:encode(list_to_binary(Bytes))}
    catch error:_ -> {error, nil}
    end.

utf8_from_bytes(Bytes) when is_binary(Bytes) ->
    case unicode:characters_to_binary(Bytes, utf8, utf8) of
        Bin when is_binary(Bin) -> {ok, Bin};
        _ -> {error, <<"invalid utf-8">>}
    end.

gunzip_single_member(Compressed, MaxBytes) when is_binary(Compressed), is_integer(MaxBytes), MaxBytes >= 0 ->
    case byte_size(Compressed) < 18 of
        true -> {error, {native_decompression, <<"gzip input too short">>}};
        false -> parse_gzip_header(Compressed, MaxBytes)
    end;
gunzip_single_member(_, _) ->
    {error, {native_decompression, <<"invalid gzip input or max_bytes">>}}.

parse_gzip_header(<<16#1f, 16#8b, 8, Flg, _Mtime:32, _Xfl, _Os, _/binary>> = Compressed, MaxBytes) ->
    case (Flg band 16#E0) =/= 0 of
        true ->
            {error, {native_decompression, <<"reserved gzip header flags set">>}};
        false ->
            case skip_optional_headers(Compressed, Flg, 10) of
                {error, Reason} ->
                    {error, {native_decompression, Reason}};
                {ok, DeflateStart} ->
                    TotalLen = byte_size(Compressed),
                    case TotalLen - DeflateStart < 8 of
                        true ->
                            {error, {native_decompression, <<"truncated gzip trailer">>}};
                        false ->
                            DeflateLen = TotalLen - DeflateStart - 8,
                            DeflatePart = binary:part(Compressed, DeflateStart, DeflateLen),
                            <<ExpectedCrc:32/little, ExpectedIsize:32/little>> =
                                binary:part(Compressed, TotalLen - 8, 8),
                            inflate_and_verify(DeflatePart, ExpectedCrc, ExpectedIsize, MaxBytes)
                    end
            end
    end;
parse_gzip_header(<<16#1f, 16#8b, _Cm, _/binary>>, _) ->
    {error, {native_decompression, <<"unsupported gzip compression method">>}};
parse_gzip_header(_, _) ->
    {error, {native_decompression, <<"invalid gzip magic">>}}.

skip_optional_headers(Bin, Flg, Pos0) ->
    case skip_fextra(Bin, Flg, Pos0) of
        {error, _} = Err -> Err;
        {ok, Pos1} ->
            case skip_cstring(Bin, (Flg band 16#08) =/= 0, Pos1, <<"unterminated gzip filename">>) of
                {error, _} = Err -> Err;
                {ok, Pos2} ->
                    case skip_cstring(Bin, (Flg band 16#10) =/= 0, Pos2, <<"unterminated gzip comment">>) of
                        {error, _} = Err -> Err;
                        {ok, Pos3} -> verify_fhcrc(Bin, (Flg band 16#02) =/= 0, Pos3)
                    end
            end
    end.

skip_fextra(_Bin, Flg, Pos) when (Flg band 16#04) =:= 0 ->
    {ok, Pos};
skip_fextra(Bin, _Flg, Pos) ->
    case Pos + 2 > byte_size(Bin) of
        true -> {error, <<"truncated gzip extra length">>};
        false ->
            <<Xlen:16/little>> = binary:part(Bin, Pos, 2),
            Next = Pos + 2 + Xlen,
            case Next > byte_size(Bin) of
                true -> {error, <<"truncated gzip extra field">>};
                false -> {ok, Next}
            end
    end.

skip_cstring(_Bin, false, Pos, _ErrMsg) ->
    {ok, Pos};
skip_cstring(Bin, true, Pos, ErrMsg) ->
    case Pos >= byte_size(Bin) of
        true -> {error, ErrMsg};
        false ->
            Rest = binary:part(Bin, Pos, byte_size(Bin) - Pos),
            case binary:match(Rest, <<0>>) of
                nomatch -> {error, ErrMsg};
                {Idx, 1} -> {ok, Pos + Idx + 1}
            end
    end.

verify_fhcrc(_Bin, false, Pos) ->
    {ok, Pos};
verify_fhcrc(Bin, true, Pos) ->
    case Pos + 2 > byte_size(Bin) of
        true -> {error, <<"truncated gzip header crc16">>};
        false ->
            Header = binary:part(Bin, 0, Pos),
            Expected = erlang:crc32(Header) band 16#FFFF,
            <<Observed:16/little>> = binary:part(Bin, Pos, 2),
            case Observed =:= Expected of
                true -> {ok, Pos + 2};
                false -> {error, <<"gzip header crc16 mismatch">>}
            end
    end.

inflate_and_verify(DeflatePart, ExpectedCrc, ExpectedIsize, MaxBytes) ->
    case inflate_bounded(DeflatePart, MaxBytes) of
        {error, _} = Err ->
            Err;
        {ok, Plain} ->
            ActualCrc = erlang:crc32(Plain),
            ActualIsize = byte_size(Plain) band 16#FFFFFFFF,
            if
                ActualCrc =/= ExpectedCrc ->
                    {error, {native_decompression, <<"gzip crc32 mismatch">>}};
                ActualIsize =/= ExpectedIsize ->
                    {error, {native_decompression, <<"gzip isize mismatch">>}};
                true ->
                    case byte_size(DeflatePart) > 0 andalso
                         is_complete_deflate(binary:part(DeflatePart, 0, byte_size(DeflatePart) - 1), MaxBytes) of
                        true ->
                            {error, {native_decompression, <<"trailing bytes or multi-member gzip stream rejected">>}};
                        false ->
                            {ok, Plain}
                    end
            end
    end.

inflate_bounded(DeflatePart, MaxBytes) ->
    Z = zlib:open(),
    try
        ok = zlib:inflateInit(Z, -15),
        case inflate_loop(Z, DeflatePart, MaxBytes, 0, []) of
            {error, _} = Err ->
                Err;
            {ok, Chunks} ->
                case try zlib:inflateEnd(Z) catch _:_ -> error end of
                    ok -> {ok, iolist_to_binary(lists:reverse(Chunks))};
                    _ -> {error, {native_decompression, <<"truncated deflate stream">>}}
                end
        end
    catch
        error:_ ->
            {error, {native_decompression, <<"invalid deflate stream">>}}
    after
        try zlib:close(Z) catch _:_ -> ok end
    end.

inflate_loop(Z, Input, MaxBytes, AccSize, Acc) ->
    case zlib:safeInflate(Z, Input) of
        {continue, Out} ->
            ChunkSize = iolist_size(Out),
            NextSize = AccSize + ChunkSize,
            case NextSize > MaxBytes of
                true -> {error, {native_size_limit_exceeded, MaxBytes, MaxBytes + 1}};
                false -> inflate_loop(Z, <<>>, MaxBytes, NextSize, [Out | Acc])
            end;
        {finished, Out} ->
            ChunkSize = iolist_size(Out),
            NextSize = AccSize + ChunkSize,
            case NextSize > MaxBytes of
                true -> {error, {native_size_limit_exceeded, MaxBytes, MaxBytes + 1}};
                false -> {ok, [Out | Acc]}
            end
    end.

is_complete_deflate(DeflatePrefix, MaxBytes) ->
    case inflate_bounded(DeflatePrefix, MaxBytes) of
        {ok, _} -> true;
        {error, _} -> false
    end.
