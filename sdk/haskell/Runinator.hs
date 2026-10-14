{-# LANGUAGE ForeignFunctionInterface, ScopedTypeVariables, DeriveGeneric, OverloadedStrings #-}
module Runinator (Context, ProviderError(..), ErrorDescriptor(..), descriptorError, Action, runAction,
 checkpoint, deadlineSeconds, workspace, operationKey, message, progress, emit, artifact,
 ProcessRequest(..), ProcessResult(..), exec) where
import Control.Exception
import Data.Aeson
import Data.Aeson.Types (parseEither)
import qualified Data.ByteString as BS
import qualified Data.ByteString.Lazy as BL
import qualified Data.Text as T
import qualified Data.Map.Strict as Map
import Data.Typeable
import Foreign
import Foreign.C
import GHC.Generics
import System.Exit

data Context = Context (Ptr ())
data ProviderError = ProviderError {errorCode :: String, errorKey :: String, errorMessage :: String} deriving (Show, Typeable)
instance Exception ProviderError
data ErrorDescriptor = ErrorDescriptor {code :: String, key :: String, summary :: String}
descriptorError :: ErrorDescriptor -> Maybe String -> ProviderError
descriptorError descriptor detail = ProviderError (code descriptor) (key descriptor) (maybe (summary descriptor) ((summary descriptor ++ ": ") ++) detail)
type Action i o = i -> Context -> IO o
foreign import ccall "wrapper" callback :: (Ptr () -> Ptr () -> IO (Ptr ())) -> IO (FunPtr (Ptr () -> Ptr () -> IO (Ptr ())))
foreign import ccall safe "runi_run_one" nativeRun :: CString -> FunPtr (Ptr () -> Ptr () -> IO (Ptr ())) -> IO CInt
foreign import ccall unsafe "runi_encode" nativeEncode :: Ptr () -> IO CString
foreign import ccall unsafe "runi_decode" nativeDecode :: Ptr () -> CString -> IO (Ptr ())
foreign import ccall unsafe "runi_error" nativeError :: Ptr () -> CString -> CString -> CString -> IO ()
foreign import ccall safe "runi_call_json" nativeService :: Ptr () -> CString -> CString -> IO CString
foreign import ccall unsafe "runi_free" nativeFree :: Ptr a -> IO ()
withJSON :: ToJSON a => a -> (CString -> IO b) -> IO b
withJSON value = BS.useAsCString (BL.toStrict $ encode value)
report :: Ptr () -> ProviderError -> IO ()
report context err = withCString (errorCode err) $ \c -> withCString (errorKey err) $ \k -> withCString (errorMessage err) $ nativeError context c k
runAction :: forall i o. (FromJSON i, ToJSON o) => String -> Action i o -> IO ()
runAction name action = bracket (callback handler) freeHaskellFunPtr $ \fn -> do
 status <- withCString name $ \n -> nativeRun n fn
 if status == 0 then pure () else exitFailure
 where
 handler input context = handle (failed context) $ do
  bytes <- nativeEncode input >>= BS.packCString
  value <- case eitherDecodeStrict' bytes of
   Left err -> throwIO $ ProviderError "FUNC001" "packages.invalid_request" err
   Right item -> pure (item :: i)
  result <- action value (Context context)
  withJSON result $ nativeDecode context
 failed context (err :: SomeException) = do
  report context $ maybe (ProviderError "FUNC004" "packages.reported_error" $ displayException err) id (fromException err)
  pure nullPtr
service :: FromJSON a => Context -> String -> Value -> IO a
service (Context context) operation arguments = do
 response <- withCString operation $ \op -> withJSON arguments $ nativeService context op
 if response == nullPtr then throwIO (ProviderError "FUNC004" "packages.reported_error" "SDK service allocation failed") else pure ()
 bytes <- BS.packCString response `finally` nativeFree response
 envelope <- case eitherDecodeStrict' bytes of Left err -> throwIO $ ProviderError "FUNC004" "packages.reported_error" err; Right value -> pure value
 let parseResponse = withObject "SDK response" $ \o -> do
      ok <- o .: "ok"
      if ok then Right <$> o .: "result" else Left <$> (ProviderError <$> o .: "code" <*> o .: "key" <*> o .: "message")
 case parseEither parseResponse envelope of
  Left err -> throwIO $ ProviderError "FUNC004" "packages.reported_error" err
  Right (Left err) -> throwIO err
  Right (Right value) -> pure value
checkpoint :: Context -> IO ()
checkpoint context = (service context "checkpoint" Null :: IO Value) >> pure ()
deadlineSeconds :: Context -> IO Double
deadlineSeconds context = service context "deadline" Null
workspace :: Context -> IO (Maybe T.Text)
workspace context = service context "workspace" Null
operationKey :: Context -> Maybe T.Text -> IO T.Text
operationKey context keyValue = service context "operation_key" (toJSON keyValue)
message :: Context -> T.Text -> IO ()
message context text = (service context "message" (String text) :: IO Value) >> pure ()
progress :: ToJSON a => Context -> T.Text -> a -> IO ()
progress context kind payload = emitService context "progress" (object ["kind" .= kind,"payload" .= payload])
emit :: Context -> Value -> IO ()
emit context = emitService context "emit"
emitService :: Context -> String -> Value -> IO ()
emitService context operation payload = (service context operation payload :: IO Value) >> pure ()
artifact :: Context -> T.Text -> BS.ByteString -> T.Text -> Value -> IO T.Text
artifact context name content mime metadata = service context "artifact" (object ["name" .= name,"content" .= BS.unpack content,"mime_type" .= mime,"metadata" .= metadata])
data ProcessRequest = ProcessRequest {argv :: [T.Text],cwd :: Maybe T.Text,environment :: Map.Map T.Text T.Text,remove_environment :: [T.Text]} deriving (Generic)
instance ToJSON ProcessRequest
data ProcessResult = ProcessResult {stdout :: T.Text,stderr :: T.Text,status :: Int} deriving (Show,Generic)
instance FromJSON ProcessResult
exec :: Context -> ProcessRequest -> IO ProcessResult
exec context request = service context "exec" (toJSON request)
