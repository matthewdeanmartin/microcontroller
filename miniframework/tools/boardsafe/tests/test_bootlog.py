"""Boot summaries for every firmware generation (no serial port)."""
import pytest

from boardsafe.bootlog import summarize


@pytest.mark.parametrize(('text', 'code', 'summary'), [
    ('Ready at https://mastomini-bots.local/app/ (https://192.168.1.170/app/)', 0, 'ready, address 192.168.1.170'),
    ('Ready at https://nanacoin.local after 9100 ms; board s3', 0, 'address https://nanacoin.local'),
    ('No Wi-Fi in this build', 2, 'no Wi-Fi credentials'),
    ('Setup network leaf-1234 is up', 1, 'setup mode, network leaf-1234'),
    ('Could not join household (timeout); trying again in 5 s', 3, 'could not join household (timeout)'),
    ('Wi-Fi connect failed (ESP_ERR_TIMEOUT); last disconnect reason 201; retrying', 3, '(ESP_ERR_TIMEOUT)'),
    ('waiting for download', 1, 'download mode'),
    ('Guru Meditation Error: Core 0 panic', 1, 'reported an error'),
    ('', 1, 'nothing more'),
])
def test_summaries(text, code, summary, capsys):
    assert summarize(text) == code
    assert summary in capsys.readouterr().out
