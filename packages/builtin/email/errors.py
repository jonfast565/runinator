import json
import smtplib

import httpx
from runinator_sdk import ProviderError, error_dictionary

_dictionary = error_dictionary(__file__)
INVALID_PARAMS = _dictionary["INVALID_PARAMS"]
INVALID = _dictionary["INVALID"]
SMTP_CONFIG = _dictionary["SMTP_CONFIG"]
SMTP_SEND = _dictionary["SMTP_SEND"]
RUNTIME = _dictionary["RUNTIME"]
UNKNOWN_ACTION = _dictionary["UNKNOWN_ACTION"]
NOTIFICATION_INVALID_PARAMS = _dictionary["NOTIFICATION_INVALID_PARAMS"]
NOTIFICATION_SERVICE_URL = _dictionary["NOTIFICATION_SERVICE_URL"]
NOTIFICATION_POST = _dictionary["NOTIFICATION_POST"]
NOTIFICATION_RESPONSE = _dictionary["NOTIFICATION_RESPONSE"]


def translate(error):
    if isinstance(error, ProviderError):
        return error
    if isinstance(error, json.JSONDecodeError):
        return NOTIFICATION_RESPONSE.error(error)
    if isinstance(error, httpx.HTTPError):
        return NOTIFICATION_POST.error(error)
    if isinstance(error, (smtplib.SMTPException, OSError)):
        return SMTP_SEND.error(error)
    if isinstance(error, (ValueError, TypeError, KeyError)):
        return INVALID_PARAMS.error(error)
    return None
