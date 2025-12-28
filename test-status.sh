#!/usr/bin/env bash

set -e

echo "Starting daemon in background..."
./target/debug/wwhisper daemon &
DAEMON_PID=$!

sleep 1

echo "Starting status stream (will run in background)..."
./target/debug/wwhisper status &
STATUS_PID=$!

sleep 1

echo ""
echo "Sending start command..."
./target/debug/wwhisper start

sleep 2

echo ""
echo "Sending stop command..."
./target/debug/wwhisper stop

sleep 2

echo ""
echo "Cleaning up..."
kill $STATUS_PID 2>/dev/null || true
kill $DAEMON_PID 2>/dev/null || true

echo "Test complete!"
